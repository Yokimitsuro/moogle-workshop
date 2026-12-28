//! Safe use of the disk. Nothing here knows about transactions.

mod content;
mod paths;

use crate::{InstallControl, InstallError, InstallEvent};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

pub(crate) use content::{
    copy_verified, expect_hash, expect_hash_phase, hash, hash_phase, publish,
};
pub(crate) use paths::{destination_at, file_at, is_missing, node, portable, root};

pub(crate) const WORKSPACE: &str = ".moogle-workshop-transactions";
pub(crate) const TOOLS_WORKSPACE: &str = ".moogle-workshop-tool-transactions";
pub(crate) const ASSETS_WORKSPACE: &str = ".moogle-workshop-asset-transactions";
pub(crate) const MAX_ENTRIES: usize = 4096;
const MAX_FILE: u64 = 64 * 1024 * 1024 * 1024;
const MAX_LEVELS: usize = 32;

pub(crate) type Observer<'a> = dyn FnMut(InstallEvent) -> InstallControl + 'a;

pub(crate) fn emit(observer: &mut Observer<'_>, event: InstallEvent) -> Result<(), InstallError> {
    match observer(event) {
        InstallControl::Continue => Ok(()),
        InstallControl::Cancel => Err(InstallError::Cancelled),
    }
}

pub(crate) fn sync_directory(path: &Path) -> Result<(), InstallError> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path; // Process-crash recovery only; no Windows power-loss guarantee.
    Ok(())
}

/// Moves a file inside the same disk. It replaces the one at `to`.
pub(crate) fn move_file(from: &Path, to: &Path) -> Result<(), InstallError> {
    fs::rename(from, to)?;
    sync_directory(parent(from)?)?;
    sync_directory(parent(to)?)
}

pub(crate) fn remove_file(path: &Path) -> Result<(), InstallError> {
    fs::remove_file(path)?;
    sync_directory(parent(path)?)
}

pub(crate) fn create_directory(path: &Path) -> Result<(), InstallError> {
    fs::create_dir(path)?;
    sync_directory(parent(path)?)
}

fn parent(path: &Path) -> Result<&Path, InstallError> {
    path.parent()
        .ok_or_else(|| InstallError::UnsafePath(path.to_owned()))
}

/// The size of a file, or zero if it does not exist.
pub(crate) fn length(path: &Path) -> Result<u64, InstallError> {
    match node(path, false) {
        Ok(metadata) => Ok(metadata.len()),
        Err(error) if is_missing(&error) => Ok(0),
        Err(error) => Err(error),
    }
}

/// Reads a small file. A larger one is an error.
pub(crate) fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, InstallError> {
    if node(path, false)?.len() > limit {
        return Err(InstallError::Limit);
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(InstallError::Limit);
    }
    Ok(bytes)
}
