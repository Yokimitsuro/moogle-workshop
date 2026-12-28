//! Bounded local-filesystem primitives. See docs/filesystem-transactions.md.
use crate::{Digest, InstallControl, InstallError, InstallEvent, InstallPath};
use sha2::{Digest as _, Sha256};
use std::fs::{self, File, Metadata};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use tempfile::NamedTempFile;

pub(crate) const WORKSPACE: &str = ".moogle-workshop-transactions";
pub(crate) const TOOLS_WORKSPACE: &str = ".moogle-workshop-tool-transactions";
pub(crate) const ASSETS_WORKSPACE: &str = ".moogle-workshop-asset-transactions";
pub(crate) const MAX_FILE: u64 = 64 * 1024 * 1024 * 1024;
pub(crate) const MAX_ENTRIES: usize = 4096;
pub(crate) const MAX_JOURNAL: u64 = 16 * 1024 * 1024;
pub(crate) type Observer<'a> = dyn FnMut(InstallEvent) -> InstallControl + 'a;

pub(crate) fn emit(observer: &mut Observer<'_>, event: InstallEvent) -> Result<(), InstallError> {
    match observer(event) {
        InstallControl::Continue => Ok(()),
        InstallControl::Cancel => Err(InstallError::Cancelled),
    }
}

fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_type().is_symlink() || metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

pub(crate) fn node(path: &Path, directory: bool) -> Result<Metadata, InstallError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))?;
    if is_link(&metadata)
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(InstallError::UnsafePath(path.to_owned()));
    }
    Ok(metadata)
}

pub(crate) fn root(path: &Path) -> Result<PathBuf, InstallError> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(InstallError::UnsafePath(path.to_owned()));
    }
    for component in path.components() {
        // A Windows disk prefix on its own is not an absolute directory yet.
        if let Component::Prefix(prefix) = component
            && !matches!(
                prefix.kind(),
                std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
            )
        {
            return Err(InstallError::UnsafePath(path.to_owned()));
        }
    }
    // The caller-selected root is the trust boundary. System-managed ancestors
    // may be links (notably /var on macOS), so resolve them once. Every path
    // below the canonical root is still checked without following links.
    node(path, true)?;
    let canonical = path.canonicalize()?;
    node(&canonical, true)?;
    Ok(canonical)
}

/// Conservative, identical alias rules on Windows and Unix, including reserved DOS names.
pub(crate) fn portable(path: &InstallPath) -> Result<String, InstallError> {
    let reject = || InstallError::UnsafePath(path.as_path().to_owned());
    let mut components = Vec::new();
    for component in path.as_path().components() {
        let Component::Normal(name) = component else {
            return Err(reject());
        };
        let name = name.to_str().ok_or_else(reject)?;
        let stem = name
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if name.is_empty()
            || name.len() > 255
            || !name.is_ascii()
            || name.bytes().any(|b| b < 32 || b"<>:\"|?*\\/".contains(&b))
            || name.ends_with(['.', ' '])
            || matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && matches!(stem.as_bytes()[3], b'1'..=b'9'))
        {
            return Err(reject());
        }
        components.push(name.to_ascii_lowercase());
    }
    let key = components.join("/");
    if key.len() > 2048 || components.first().is_none_or(|c| c == WORKSPACE) {
        return Err(reject());
    }
    Ok(key)
}

/// Every parent must already exist. This engine never creates game directories.
pub(crate) fn file_at(root: &Path, relative: &InstallPath) -> Result<PathBuf, InstallError> {
    destination_at(root, relative, false).map(|(path, _)| path)
}

/// Preflight/recovery may tolerate missing parents only for newly added files.
/// Returns the absent parents in creation order, without changing the filesystem.
pub(crate) fn destination_at(
    root: &Path,
    relative: &InstallPath,
    allow_missing: bool,
) -> Result<(PathBuf, Vec<InstallPath>), InstallError> {
    portable(relative)?;
    node(root, true)?;
    let path = root.join(relative.as_path());
    let mut cursor = root.to_owned();
    let mut missing = Vec::new();
    let components: Vec<_> = relative.as_path().components().collect();
    if components.len() > 32 {
        return Err(InstallError::Limit);
    }
    for component in &components[..components.len() - 1] {
        cursor.push(component);
        match node(&cursor, true) {
            Ok(_) => (),
            Err(InstallError::Io(error))
                if allow_missing && error.kind() == io::ErrorKind::NotFound =>
            {
                missing.push(
                    InstallPath::new(cursor.strip_prefix(root).unwrap().to_owned())
                        .map_err(|_| InstallError::UnsafePath(cursor.clone()))?,
                );
                continue;
            }
            Err(error) => return Err(error),
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if fs::metadata(&cursor)?.dev() != fs::metadata(root)?.dev() {
                return Err(InstallError::UnsafePath(cursor));
            }
        }
    }
    match node(&path, false) {
        Ok(_) => (),
        Err(InstallError::Io(error)) if error.kind() == io::ErrorKind::NotFound => (),
        Err(error) => return Err(error),
    }
    Ok((path, missing))
}

pub(crate) fn sync_directory(path: &Path) -> Result<(), InstallError> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path; // Process-crash recovery only; no Windows power-loss guarantee.
    Ok(())
}

fn stream(
    path: &Path,
    output: &mut dyn Write,
    observer: &mut Observer<'_>,
    phase: &'static str,
    entry: usize,
) -> Result<Digest, InstallError> {
    let size = node(path, false)?.len();
    if size > MAX_FILE {
        return Err(InstallError::Limit);
    }
    let mut input = File::open(path)?;
    let mut hasher = Sha256::new();
    // Large PC containers are commonly several GiB. A heap buffer keeps stack
    // usage bounded while reducing syscall overhead for every verified pass.
    // One extra byte lets a grown file be noticed without a second pass.
    let mut buffer = vec![0; size.saturating_add(1).min(1024 * 1024) as usize];
    let mut completed = 0u64;
    emit(
        observer,
        InstallEvent::Bytes {
            phase,
            entry,
            completed,
            total: size,
        },
    )?;
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        completed += count as u64;
        if completed > size {
            return Err(InstallError::Changed(path.to_owned()));
        }
        output.write_all(&buffer[..count])?;
        hasher.update(&buffer[..count]);
        emit(
            observer,
            InstallEvent::Bytes {
                phase,
                entry,
                completed,
                total: size,
            },
        )?;
    }
    if completed != size {
        return Err(InstallError::Changed(path.to_owned()));
    }
    Ok(Digest::new(hasher.finalize().into()))
}

pub(crate) fn hash(
    path: &Path,
    observer: &mut Observer<'_>,
    entry: usize,
) -> Result<Option<Digest>, InstallError> {
    hash_phase(path, observer, "checking", entry)
}

pub(crate) fn hash_phase(
    path: &Path,
    observer: &mut Observer<'_>,
    phase: &'static str,
    entry: usize,
) -> Result<Option<Digest>, InstallError> {
    match node(path, false) {
        Ok(_) => stream(path, &mut io::sink(), observer, phase, entry).map(Some),
        Err(InstallError::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub(crate) fn expect_hash(
    path: &Path,
    expected: Option<Digest>,
    observer: &mut Observer<'_>,
    entry: usize,
) -> Result<(), InstallError> {
    expect_hash_phase(path, expected, observer, "checking", entry)
}

pub(crate) fn expect_hash_phase(
    path: &Path,
    expected: Option<Digest>,
    observer: &mut Observer<'_>,
    phase: &'static str,
    entry: usize,
) -> Result<(), InstallError> {
    if hash_phase(path, observer, phase, entry)? != expected {
        return Err(InstallError::Changed(path.to_owned()));
    }
    Ok(())
}

/// Writes only a new temporary inode; never truncates an existing destination.
pub(crate) fn copy_verified(
    source: &Path,
    parent: &Path,
    expected: Digest,
    observer: &mut Observer<'_>,
    phase: &'static str,
    entry: usize,
) -> Result<NamedTempFile, InstallError> {
    node(parent, true)?;
    let permissions = node(source, false)?.permissions();
    let mut temporary = NamedTempFile::new_in(parent)?;
    if stream(source, temporary.as_file_mut(), observer, phase, entry)? != expected {
        return Err(InstallError::Changed(source.to_owned()));
    }
    temporary.as_file().set_permissions(permissions)?;
    temporary.as_file().sync_all()?;
    // `stream` hashes the exact bytes passed to `write_all`, and `sync_all`
    // makes that temporary durable. Callers verify the published destination
    // at their transaction boundary, so reading the temporary a second time
    // only doubles multi-GiB container I/O without adding another trust check.
    Ok(temporary)
}

pub(crate) fn publish(
    temporary: NamedTempFile,
    destination: &Path,
    replace: bool,
) -> Result<(), InstallError> {
    let source_parent = temporary.path().parent().unwrap().to_owned();
    if replace {
        temporary
            .persist(destination)
            .map_err(|e| InstallError::Io(e.error))?;
    } else {
        temporary
            .persist_noclobber(destination)
            .map_err(|e| InstallError::Io(e.error))?;
    }
    sync_directory(&source_parent)?;
    sync_directory(
        destination
            .parent()
            .ok_or_else(|| InstallError::UnsafePath(destination.to_owned()))?,
    )
}

#[cfg(all(test, unix))]
mod root_tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn accepts_a_real_root_below_a_linked_system_style_ancestor() {
        let temporary = tempfile::tempdir().unwrap();
        let real_parent = temporary.path().join("real");
        let installation = real_parent.join("game");
        fs::create_dir_all(&installation).unwrap();
        let linked_parent = temporary.path().join("linked");
        symlink(&real_parent, &linked_parent).unwrap();

        assert_eq!(
            root(&linked_parent.join("game")).unwrap(),
            installation.canonicalize().unwrap()
        );
    }

    #[test]
    fn rejects_a_link_as_the_selected_root() {
        let temporary = tempfile::tempdir().unwrap();
        let installation = temporary.path().join("game");
        fs::create_dir(&installation).unwrap();
        let linked_root = temporary.path().join("linked-game");
        symlink(&installation, &linked_root).unwrap();

        assert!(matches!(
            root(&linked_root),
            Err(InstallError::UnsafePath(path)) if path == linked_root
        ));
    }
}
