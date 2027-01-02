use std::fs;
use std::io::{self};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::Manager as _;
use tempfile::TempDir;

use crate::library::storage::Storage;

/// How much older than the start of the application its leftovers are. Some disks round the time.
pub(super) const LEFTOVER_AGE: Duration = Duration::from_secs(3);
/// How long a download that was not finished can wait to go on.
const DOWNLOAD_AGE: Duration = Duration::from_secs(4 * 24 * 60 * 60);

/// A folder for the files of one job. It is deleted when this is dropped.
pub(crate) fn session(app: &tauri::AppHandle) -> Result<TempDir, String> {
    let storage = Storage::read(app)?;
    storage.require_folder()?;
    let root = storage.import_staging();
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    tempfile::Builder::new()
        .prefix("job-")
        .tempdir_in(root)
        .map_err(|error| error.to_string())
}

/// The same for the optional files of KHMelonMix. It has the name of a prepared game, to be cleaned
/// like one.
pub(crate) fn asset_session(app: &tauri::AppHandle) -> Result<TempDir, String> {
    let root = install_staging(app)?;
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    tempfile::Builder::new()
        .prefix("moogle-khmelonmix-stage-")
        .tempdir_in(root)
        .map_err(|error| error.to_string())
}

fn install_staging(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let cache = app.path().app_cache_dir();
    Ok(cache
        .map_err(|error| error.to_string())?
        .join("pc-hd-staging"))
}

pub(super) fn is_owned_staging_name(name: &str) -> bool {
    name.len() == 10
        && name.starts_with("job-")
        && name[4..].bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// The large files of a mod, which stay there until all of them are complete.
pub(super) fn is_download_name(name: &str) -> bool {
    name.strip_prefix("download-")
        .is_some_and(|key| key.len() == 16 && key.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// Forgets all the downloads that were not finished.
pub(crate) fn remove_downloads(root: &Path) -> Result<usize, String> {
    cleanup_stale_staging_root(root, SystemTime::now(), Duration::ZERO, is_download_name)
}

/// Work folder of one profile preparation. Closing Windows or a crash halfway leaves it behind
/// with several gigabytes inside.
pub(super) fn is_owned_install_staging_name(name: &str) -> bool {
    name.strip_prefix("moogle-")
        .and_then(|rest| rest.rsplit_once("-stage-"))
        .is_some_and(|(game, suffix)| {
            !game.is_empty()
                && suffix.len() == 6
                && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
}

pub(super) fn cleanup_stale_staging_root(
    root: &Path,
    now: SystemTime,
    age: Duration,
    is_owned: fn(&str) -> bool,
) -> Result<usize, String> {
    let metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("Import staging root is not a regular directory".into());
    }
    let canonical_root = root.canonicalize().map_err(|error| error.to_string())?;

    let mut removed = 0;
    for entry in fs::read_dir(root).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !is_owned(name) {
            continue;
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            continue;
        }
        let canonical_path = path.canonicalize().map_err(|error| error.to_string())?;
        if canonical_path.parent() != Some(canonical_root.as_path()) {
            continue;
        }
        let modified = metadata.modified().map_err(|error| error.to_string())?;
        if now.duration_since(modified).unwrap_or_default() < age {
            continue;
        }
        // Another program can be using one of them. The others go anyway.
        if fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// A mod that was still being copied to its folder when the application was closed.
fn is_unfinished_copy(name: &str) -> bool {
    name.strip_prefix(".tmp").is_some_and(|rest| {
        rest.len() == 6 && rest.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

/// Deletes the copies from before `started` that were not finished.
pub(super) fn remove_unfinished_copies(packages: &Path, started: SystemTime) -> usize {
    let files = fs::read_dir(packages).into_iter().flatten().flatten();
    let old = files.filter(|file| {
        let is_ours = file.file_name().to_str().is_some_and(is_unfinished_copy);
        let info = file.metadata().ok().filter(fs::Metadata::is_file);
        let modified = info.and_then(|info| info.modified().ok());
        let age = modified.and_then(|modified| started.duration_since(modified).ok());
        is_ours && age.is_some_and(|age| age >= LEFTOVER_AGE)
    });
    old.filter(|file| fs::remove_file(file.path()).is_ok())
        .count()
}

/// Only one application can be open, so what is older than its start is of nobody. It can have many
/// gigabytes.
pub fn cleanup_stale_staging(app: &tauri::AppHandle, started: SystemTime) -> Result<usize, String> {
    let storage = Storage::read(app)?;
    let copies = remove_unfinished_copies(&storage.packages(), started);
    let imports = storage.import_staging();
    let installs = install_staging(app)?;
    let clean = |root, age, is_owned| cleanup_stale_staging_root(root, started, age, is_owned);
    let downloads = clean(&imports, DOWNLOAD_AGE, is_download_name);
    let imports = clean(&imports, LEFTOVER_AGE, is_owned_staging_name);
    let installs = clean(&installs, LEFTOVER_AGE, is_owned_install_staging_name);
    Ok(copies + downloads? + imports? + installs?)
}
