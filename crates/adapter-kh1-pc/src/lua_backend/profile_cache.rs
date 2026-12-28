//! Files of a profile, prepared once and kept outside the game.
//!
//! Each key has one folder with a list of its files. It is checked before every use
//! and built again when something is missing or damaged.

use moogle_adapter_api::ContentProvider;
use moogle_domain::Digest;
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::inputs::MAX_PLUGINS;
use super::overlays::MAX_OVERLAYS;
use super::{
    BackendInputs, OverlayContent, PANACEA_MOD_DIR, check_overlay_sizes, check_overlay_total,
    in_parallel, materialize_overlay, prepare_plugins,
};
use crate::error::{Error, Result};
use crate::io;
use crate::progress::Observer;

const MARKER: &str = "manifest-v1.txt";
const CONTENT: &str = "content";
/// Names the installation that used the folder; its date is the last use.
const LAST_USE: &str = "last-use.txt";
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
/// Recently used folders that stay available for an immediate switch.
const KEPT_FOLDERS: usize = 6;

struct Record {
    relative: String,
    size: u64,
    digest: Digest,
}

fn relative_path(destination: &str) -> Result<String> {
    let destination = destination.replace('\\', "/");
    let value = destination
        .strip_prefix(&format!("{PANACEA_MOD_DIR}/"))
        .ok_or(Error::Invalid("profile cache destination"))?;
    if value.is_empty()
        || value.len() > 4_096
        || value.split('/').any(|component| {
            component.is_empty()
                || component == "."
                || component == ".."
                || component.len() > 255
                || component.contains(':')
                || component.chars().any(char::is_control)
        })
    {
        return Err(Error::Invalid("profile cache destination"));
    }
    Ok(value.to_owned())
}

/// Sorts records and rejects names that Windows would treat as the same file.
fn sorted(mut records: Vec<Record>) -> Result<Vec<Record>> {
    if records.len() > MAX_OVERLAYS.saturating_add(MAX_PLUGINS) {
        return Err(Error::Invalid("profile cache entry limit"));
    }
    records.sort_by(|left, right| left.relative.cmp(&right.relative));
    let mut names = std::collections::BTreeSet::new();
    if !records
        .iter()
        .all(|record| names.insert(record.relative.to_ascii_lowercase()))
    {
        return Err(Error::Invalid("duplicate profile cache destination"));
    }
    Ok(records)
}

fn manifest(key: Digest, records: &[Record]) -> String {
    let mut manifest = format!("moogle-profile-cache-v1\nselection={key}\n");
    for record in records {
        manifest.push_str(&format!(
            "{}\t{}\t{}\n",
            record.digest, record.size, record.relative
        ));
    }
    manifest
}

fn read_manifest(directory: &Path, key: Digest) -> Result<Vec<Record>> {
    ensure_node(directory, true)?;
    let marker = directory.join(MARKER);
    let length = ensure_node(&marker, false)?.len();
    if length == 0 || length > MAX_MANIFEST {
        return Err(Error::Invalid("profile cache manifest size limit"));
    }
    let manifest = std::fs::read_to_string(marker)
        .map_err(|_| Error::Invalid("profile cache manifest must be UTF-8"))?;
    let mut lines = manifest.lines();
    if lines.next() != Some("moogle-profile-cache-v1")
        || lines.next() != Some(format!("selection={key}").as_str())
    {
        return Err(Error::Changed);
    }
    let mut records = Vec::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let mut fields = line.splitn(3, '\t');
        let digest = fields
            .next()
            .and_then(|value| value.parse::<Digest>().ok())
            .ok_or(Error::Invalid("profile cache manifest digest"))?;
        let size = fields
            .next()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or(Error::Invalid("profile cache manifest size"))?;
        let relative = fields
            .next()
            .ok_or(Error::Invalid("profile cache manifest path"))?;
        records.push(Record {
            relative: relative_path(&format!("{PANACEA_MOD_DIR}/{relative}"))?,
            size,
            digest,
        });
    }
    if records.is_empty() {
        return Err(Error::Changed);
    }
    sorted(records)
}

fn ensure_node(path: &Path, directory: bool) -> Result<std::fs::Metadata> {
    let metadata = std::fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(Error::Invalid("profile cache contains a reparse point"));
        }
    }
    if metadata.file_type().is_symlink()
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(Error::Invalid("profile cache contains an unexpected node"));
    }
    Ok(metadata)
}

/// Whether a cache failed validation because of its contents. Cancellation and
/// other I/O failures, such as a locked file, say nothing about the contents.
fn is_damaged(error: &Error) -> bool {
    match error {
        Error::Changed | Error::Invalid(_) => true,
        Error::Io(error) => matches!(
            error.kind(),
            std::io::ErrorKind::NotFound
                | std::io::ErrorKind::NotADirectory
                | std::io::ErrorKind::IsADirectory
        ),
        _ => false,
    }
}

/// Security software may still be reading files that were just written, which
/// makes Windows refuse to rename their folder for a moment.
fn rename_folder(from: &Path, to: &Path) -> Result<()> {
    let mut attempts = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied && attempts < 60 => {
                attempts += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            result => return Ok(result?),
        }
    }
}

/// Moves a folder out of the way in one rename and then deletes it. Neither
/// step follows links. Leftovers of a failed deletion are never read.
fn discard(cache_root: &Path, directory: &Path) -> Result<()> {
    let discarded = tempfile::Builder::new()
        .prefix(".discard-")
        .tempdir_in(cache_root)?;
    rename_folder(directory, &discarded.path().join("cache"))
}

/// Checks every file of a prepared profile. `false` means that it must be built again.
pub fn verify_profile_cache(
    cache_root: &Path,
    key: Digest,
    observer: &mut Observer<'_>,
) -> Result<bool> {
    let cache_root = match std::fs::symlink_metadata(cache_root) {
        Ok(_) => io::root(cache_root)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    match verify(&cache_root.join(key.to_string()), key, observer) {
        Ok(()) => Ok(true),
        Err(error) if is_damaged(&error) => Ok(false),
        Err(error) => Err(error),
    }
}

fn verify(directory: &Path, key: Digest, observer: &mut Observer<'_>) -> Result<()> {
    let records = read_manifest(directory, key)?;
    let content = directory.join(CONTENT);
    ensure_node(&content, true)?;
    let mut pending = vec![content.clone()];
    let mut found = 0_usize;
    while let Some(current) = pending.pop() {
        for child in std::fs::read_dir(current)? {
            let path = child?.path();
            if std::fs::symlink_metadata(&path)?.is_dir() {
                ensure_node(&path, true)?;
                pending.push(path);
            } else {
                ensure_node(&path, false)?;
                found += 1;
                if found > records.len() {
                    return Err(Error::Changed);
                }
            }
        }
    }
    if found != records.len() {
        return Err(Error::Changed);
    }
    in_parallel(
        &records,
        "verifying-profile-cache",
        observer,
        |record, observer| holds(&content.join(&record.relative), record, observer),
    )?;
    Ok(())
}

fn holds(path: &Path, record: &Record, observer: &mut Observer<'_>) -> Result<()> {
    if ensure_node(path, false)?.len() != record.size || io::hash(path, observer)? != record.digest
    {
        return Err(Error::Changed);
    }
    Ok(())
}

/// Files of other prepared profiles, by content. Only hints: every reuse is verified.
fn reusable_files(cache_root: &Path) -> BTreeMap<(Digest, u64), PathBuf> {
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(cache_root)
        .into_iter()
        .flatten()
        .flatten()
    {
        let Some(key) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<Digest>().ok())
        else {
            continue;
        };
        let content = entry.path().join(CONTENT);
        for record in read_manifest(&entry.path(), key).unwrap_or_default() {
            // Plugins may write their own settings, so that folder is never shared.
            if record.relative.split('/').nth(1) == Some("dll") {
                continue;
            }
            files
                .entry((record.digest, record.size))
                .or_insert_with(|| content.join(record.relative));
        }
    }
    files
}

/// Shares an identical file of another prepared profile instead of extracting
/// it again. Returns whether `output` now holds exactly the requested content.
fn link_identical(source: &Path, output: &Path, record: &Record) -> bool {
    if std::fs::hard_link(source, output).is_err() {
        return false;
    }
    // Checked by the caller's next verification as well, but a damaged source
    // must not spread to a new folder.
    if holds(output, record, &mut |_| true).is_ok() {
        return true;
    }
    // The caller creates this file again and reports the failure if it cannot.
    let _ = std::fs::remove_file(output);
    false
}

/// Returns the verified folder of `key`, preparing it first when necessary.
pub(super) fn prepare(
    cache_root: &Path,
    installation_root: &Path,
    key: Digest,
    inputs: &BackendInputs<'_>,
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<PathBuf> {
    std::fs::create_dir_all(cache_root)?;
    let cache_root = io::root(cache_root)?;
    let installation_root = io::root(installation_root)?;
    if cache_root.starts_with(&installation_root) || installation_root.starts_with(&cache_root) {
        return Err(Error::Invalid(
            "profile cache must be outside the game installation",
        ));
    }
    let destination = cache_root.join(key.to_string());
    if !verify_profile_cache(&cache_root, key, observer)? {
        if std::fs::symlink_metadata(&destination).is_ok() {
            discard(&cache_root, &destination)?;
        }
        build(&cache_root, &destination, key, inputs, content, observer)?;
    }
    record_use(&destination, &installation_root);
    io::root(&destination.join(CONTENT))
}

fn build(
    cache_root: &Path,
    destination: &Path,
    key: Digest,
    inputs: &BackendInputs<'_>,
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<()> {
    check_overlay_sizes(inputs.overlays)?;
    let temporary = tempfile::Builder::new()
        .prefix("profile-")
        .tempdir_in(cache_root)?;
    let folder = temporary.path().join(CONTENT);
    let workspaces = temporary.path().join("work");
    std::fs::create_dir(&folder)?;
    std::fs::create_dir(&workspaces)?;
    let plugins = prepare_plugins(inputs.plugins, content, observer)?;
    let overlays = inputs
        .overlays
        .iter()
        .enumerate()
        .map(|(index, overlay)| Ok((index, relative_path(&overlay.destination)?, overlay)))
        .collect::<Result<Vec<_>>>()?;
    // Reject aliases before a second file could replace the first one.
    let names = plugins
        .iter()
        .map(|(destination, _)| relative_path(destination))
        .chain(overlays.iter().map(|(_, relative, _)| Ok(relative.clone())))
        .map(|relative| {
            Ok(Record {
                relative: relative?,
                size: 0,
                digest: Digest::new([0; 32]),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut created = std::collections::BTreeSet::new();
    for record in sorted(names)? {
        let path = folder.join(record.relative);
        let parent = path
            .parent()
            .ok_or(Error::Invalid("profile cache destination"))?;
        if created.insert(parent.to_owned()) {
            std::fs::create_dir_all(parent)?;
        }
    }

    let reusable = reusable_files(cache_root);
    let mut records = in_parallel(
        &overlays,
        "caching-profile",
        observer,
        |(index, relative, overlay), observer| {
            let path = folder.join(relative);
            if let OverlayContent::Direct(source) = &overlay.content
                && let Some(identical) = reusable.get(&(source.digest, source.size))
            {
                let record = Record {
                    relative: relative.clone(),
                    size: source.size,
                    digest: source.digest,
                };
                if link_identical(identical, &path, &record) {
                    return Ok(record);
                }
            }
            let (size, digest) = materialize_overlay(
                overlay,
                inputs.originals,
                content,
                &path,
                &workspaces.join(index.to_string()),
                observer,
            )?;
            Ok(Record {
                relative: relative.clone(),
                size,
                digest,
            })
        },
    )?;
    check_overlay_total(records.iter().map(|record| record.size))?;
    for (destination, bytes) in plugins {
        let record = Record {
            relative: relative_path(&destination)?,
            size: bytes.len() as u64,
            digest: Digest::new(Sha256::digest(&bytes).into()),
        };
        let path = folder.join(&record.relative);
        File::create_new(&path)?.write_all(&bytes)?;
        // Security software may remove native code as soon as it is written.
        holds(&path, &record, observer)?;
        records.push(record);
    }
    std::fs::remove_dir_all(&workspaces)?;
    std::fs::write(
        temporary.path().join(MARKER),
        manifest(key, &sorted(records)?),
    )?;
    rename_folder(temporary.path(), destination)?;
    std::mem::forget(temporary);
    Ok(())
}

/// Best effort: without this note a folder is only never cleaned up.
fn record_use(folder: &Path, installation_root: &Path) {
    let _ = std::fs::write(
        folder.join(LAST_USE),
        installation_root.to_string_lossy().as_bytes(),
    );
}

/// Deletes prepared profiles that have not been used for a long time. Call it after a
/// change of profile. The newest folder of each installation always stays.
pub fn prune_profile_caches(cache_root: &Path) -> Result<usize> {
    let cache_root = io::root(cache_root)?;
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(&cache_root)? {
        let folder = entry?.path();
        let is_cache = folder
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.parse::<Digest>().is_ok());
        let note = folder.join(LAST_USE);
        if is_cache
            && ensure_node(&folder, true).is_ok()
            && let Ok(metadata) = ensure_node(&note, false)
            && let Ok(installation) = std::fs::read_to_string(&note)
        {
            let used = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            folders.push((used, installation, folder));
        }
    }
    folders.sort_by_key(|(used, ..)| std::cmp::Reverse(*used));
    let mut installations = std::collections::BTreeSet::new();
    let mut removed = 0;
    for (position, (_, installation, folder)) in folders.into_iter().enumerate() {
        if installations.insert(installation) || position < KEPT_FOLDERS {
            continue;
        }
        discard(&cache_root, &folder)?;
        removed += 1;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use moogle_adapter_api::ContentProvider;
    use moogle_domain::{ContentRef, Digest};
    use sha2::Sha256;
    use std::fs::File;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;
    use tempfile::TempDir;

    use super::*;
    use crate::error::{Error, Result};
    use crate::games::GAME;
    use crate::lua_backend::{BackendInputs, Overlay, overlay};

    /// Serves `content-<package path>` and counts how often it is read.
    #[derive(Default)]
    struct Content(AtomicUsize);

    impl ContentProvider for Content {
        fn copy_to(
            &self,
            content: &ContentRef,
            output: &mut dyn Write,
        ) -> std::result::Result<(), moogle_adapter_api::AdapterError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            output
                .write_all(&bytes(content.path.as_str()))
                .map_err(|error| moogle_adapter_api::AdapterError::Other(error.to_string()))
        }
    }

    fn bytes(name: &str) -> Vec<u8> {
        format!("content-{name}").into_bytes()
    }

    fn overlays(files: &[(&str, &str)]) -> Vec<Overlay> {
        files
            .iter()
            .map(|(target, name)| {
                let content = ContentRef {
                    package: moogle_domain::ModId::new("test.mod").unwrap(),
                    path: moogle_domain::VirtualPath::new(*name).unwrap(),
                    size: bytes(name).len() as u64,
                    digest: Digest::new(Sha256::digest(bytes(name)).into()),
                };
                overlay(GAME, target, content).unwrap()
            })
            .collect()
    }

    struct Fixture {
        temp: TempDir,
        content: Content,
    }

    impl Fixture {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            std::fs::create_dir(temp.path().join("game")).unwrap();
            Self {
                temp,
                content: Content::default(),
            }
        }

        fn cache(&self) -> PathBuf {
            self.temp.path().join("cache")
        }

        fn folder(&self, key: u8) -> PathBuf {
            self.cache().join(Digest::new([key; 32]).to_string())
        }

        fn prepare(&self, key: u8, files: &[(&str, &str)]) -> Result<PathBuf> {
            prepare(
                &self.cache(),
                &self.temp.path().join("game"),
                Digest::new([key; 32]),
                &BackendInputs::new(&[], &[], &overlays(files)),
                &self.content,
                &mut |_| true,
            )
        }

        fn verified(&self, key: u8) -> bool {
            verify_profile_cache(&self.cache(), Digest::new([key; 32]), &mut |_| true).unwrap()
        }

        fn reads(&self) -> usize {
            self.content.0.load(Ordering::Relaxed)
        }
    }

    #[test]
    fn a_changed_profile_only_reads_the_files_that_are_new() {
        let f = Fixture::new();
        let first = f
            .prepare(1, &[("a.bin", "one"), ("sub/b.bin", "two")])
            .unwrap();
        assert_eq!(f.reads(), 2);
        // The same key is verified and used as it is.
        assert_eq!(f.prepare(1, &[("a.bin", "one")]).unwrap(), first);
        assert_eq!(f.reads(), 2);

        let second = f
            .prepare(2, &[("a.bin", "three"), ("moved/b.bin", "two")])
            .unwrap();
        assert_eq!(f.reads(), 3);
        assert!(f.verified(1) && f.verified(2));
        let read = |root: &Path, name: &str| std::fs::read(root.join("kh1").join(name)).unwrap();
        assert_eq!(read(&first, "a.bin"), bytes("one"));
        assert_eq!(read(&second, "a.bin"), bytes("three"));
        assert_eq!(read(&second, "moved/b.bin"), bytes("two"));
        // Deleting one profile leaves the shared bytes of the other.
        std::fs::remove_dir_all(f.folder(1)).unwrap();
        assert!(f.verified(2));
        assert_eq!(
            std::fs::read_dir(f.cache()).unwrap().count(),
            1,
            "temporary folders must not remain"
        );
    }

    #[test]
    fn a_damaged_file_never_spreads_to_another_profile() {
        let f = Fixture::new();
        let first = f.prepare(1, &[("a.bin", "one")]).unwrap();
        let mut changed = bytes("one");
        changed[0] ^= 0xff;
        std::fs::write(first.join("kh1/a.bin"), &changed).unwrap();
        let second = f.prepare(2, &[("a.bin", "one")]).unwrap();
        assert_eq!(
            std::fs::read(second.join("kh1/a.bin")).unwrap(),
            bytes("one")
        );
        assert!(!f.verified(1));
        assert!(f.verified(2));
        f.prepare(1, &[("a.bin", "one")]).unwrap();
        assert!(f.verified(1));
    }

    #[test]
    fn aliases_and_cancellation_leave_no_folder_behind() {
        let f = Fixture::new();
        assert!(matches!(
            f.prepare(1, &[("a.bin", "one"), ("A.bin", "two")]),
            Err(Error::Invalid("duplicate profile cache destination"))
        ));
        let files = overlays(&[("a.bin", "one")]);
        assert!(matches!(
            prepare(
                &f.cache(),
                &f.temp.path().join("game"),
                Digest::new([1; 32]),
                &BackendInputs::new(&[], &[], &files),
                &f.content,
                &mut |event| event.phase != "caching-profile",
            ),
            Err(Error::Cancelled)
        ));
        assert_eq!(std::fs::read_dir(f.cache()).unwrap().count(), 0);
    }

    #[test]
    fn cleaning_keeps_recent_active_and_unknown_folders() {
        let f = Fixture::new();
        let now = SystemTime::now();
        let used = |key: u8, installation: &str, age: u64| {
            f.prepare(key, &[("a.bin", "one")]).unwrap();
            let note = f.folder(key).join(LAST_USE);
            std::fs::write(&note, installation).unwrap();
            File::options()
                .write(true)
                .open(&note)
                .unwrap()
                .set_modified(now - Duration::from_secs(age))
                .unwrap();
        };
        // The only folder of another installation is old, but may be active.
        used(100, "other", 9_999);
        used(101, "other", 10_000);
        for key in 0..8 {
            used(key, "game", u64::from(key));
        }
        f.prepare(200, &[("a.bin", "one")]).unwrap();
        std::fs::remove_file(f.folder(200).join(LAST_USE)).unwrap();
        std::fs::write(f.cache().join("unrelated.txt"), b"keep").unwrap();

        assert_eq!(prune_profile_caches(&f.cache()).unwrap(), 3);
        for key in [0, 1, 2, 3, 4, 5, 100, 200] {
            assert!(f.verified(key), "{key}");
        }
        for key in [6, 7, 101] {
            assert!(!f.folder(key).exists(), "{key}");
        }
        assert!(f.cache().join("unrelated.txt").exists());
        assert_eq!(prune_profile_caches(&f.cache()).unwrap(), 0);
    }
}
