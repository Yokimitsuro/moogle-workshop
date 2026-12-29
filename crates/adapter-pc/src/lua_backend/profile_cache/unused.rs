//! Deletes the prepared profiles that are not used any more.

use moogle_domain::Digest;
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::folders::{discard, ensure_node};
use crate::error::Result;
use crate::io;

/// Has the folder of the game that used the profile. Its date is the last use.
pub(super) const LAST_USE: &str = "last-use.txt";
/// The last ones stay, to change between them quickly.
const KEPT_FOLDERS: usize = 6;

/// If this fails, the folder is only never cleaned.
pub(super) fn record_use(folder: &Path, installation_root: &Path) {
    let _ = std::fs::write(
        folder.join(LAST_USE),
        installation_root.to_string_lossy().as_bytes(),
    );
}

/// Call it after a change of profile. The newest one of each game folder always stays.
pub fn prune_profile_caches(cache_root: &Path) -> Result<usize> {
    remove_except(&io::root(cache_root)?, KEPT_FOLDERS)
}

/// Leaves only the newest one of each game folder, because the game can still read it.
pub fn keep_active_profile_caches(cache_root: &Path) -> Result<usize> {
    remove_except(&io::root(cache_root)?, 0)
}

/// Deletes the ones of a game folder that does not read them any more. When it is empty,
/// `cache_root` is deleted too.
pub fn forget_profile_caches(cache_root: &Path, installation_root: &Path) -> Result<()> {
    let cache_root = io::root(cache_root)?;
    let installation_root = io::root(installation_root)?;
    for used in used_folders(&cache_root)? {
        if used.installation == installation_root.to_string_lossy() {
            discard(&cache_root, &used.folder)?;
        }
    }
    // It fails if something is left.
    let _ = std::fs::remove_dir(&cache_root);
    Ok(())
}

struct Used {
    last: SystemTime,
    installation: String,
    folder: PathBuf,
}

/// The newest first.
fn used_folders(cache_root: &Path) -> Result<Vec<Used>> {
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(cache_root)? {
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
            folders.push(Used {
                last: metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                installation,
                folder,
            });
        }
    }
    folders.sort_by_key(|used| Reverse(used.last));
    Ok(folders)
}

fn remove_except(cache_root: &Path, newest: usize) -> Result<usize> {
    let mut installations = BTreeSet::new();
    let mut removed = 0;
    for (position, used) in used_folders(cache_root)?.into_iter().enumerate() {
        if installations.insert(used.installation) || position < newest {
            continue;
        }
        discard(cache_root, &used.folder)?;
        removed += 1;
    }
    Ok(removed)
}
