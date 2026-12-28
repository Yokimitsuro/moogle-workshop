//! Checks, moves and deletes the folders of the cache.

use std::fs::Metadata;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use crate::error::{Error, Result};

#[cfg(windows)]
const REPARSE_POINT: u32 = 0x400;

/// It must be a real folder or a real file, not a link.
pub(super) fn ensure_node(path: &Path, directory: bool) -> Result<Metadata> {
    let metadata = std::fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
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

/// Windows does not rename a folder while an antivirus reads its new files, so it tries again.
pub(super) fn rename_folder(from: &Path, to: &Path) -> Result<()> {
    let mut attempts = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied && attempts < 60 => {
                attempts += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            result => return Ok(result?),
        }
    }
}

/// Moves a folder first and then deletes it, so nobody finds it half deleted.
pub(super) fn discard(cache_root: &Path, directory: &Path) -> Result<()> {
    let discarded = tempfile::Builder::new()
        .prefix(".discard-")
        .tempdir_in(cache_root)?;
    rename_folder(directory, &discarded.path().join("cache"))
}
