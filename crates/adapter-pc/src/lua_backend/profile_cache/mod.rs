//! Files of a profile, prepared once and kept outside the game.
//!
//! Each key has a folder with a list of its files. It is checked before every use, and built
//! again when something is missing or damaged.

mod build;
mod folders;
mod manifest;
#[cfg(test)]
mod tests;
mod unused;

use moogle_adapter_api::{ContentProvider, Observer};
use moogle_domain::Digest;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use self::build::build;
use self::folders::{discard, ensure_node};
use self::manifest::{Record, read_manifest};
use self::unused::record_use;
pub use self::unused::{forget_profile_caches, keep_active_profile_caches, prune_profile_caches};
use super::inputs::BackendInputs;
use super::overlays::in_parallel;
use crate::error::{Error, Result};
use crate::io;

const CONTENT: &str = "content";

/// Returns the folder of `key`. It is prepared first if it is needed.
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

/// Checks every file of a prepared profile. `false` means that it must be built again.
pub fn verify_profile_cache(
    cache_root: &Path,
    key: Digest,
    observer: &mut Observer<'_>,
) -> Result<bool> {
    let cache_root = match std::fs::symlink_metadata(cache_root) {
        Ok(_) => io::root(cache_root)?,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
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

/// Whether the files are wrong. Other errors, such as a file in use, do not mean that.
fn is_damaged(error: &Error) -> bool {
    match error {
        Error::Changed | Error::Invalid(_) => true,
        Error::Io(error) => matches!(
            error.kind(),
            ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::IsADirectory
        ),
        _ => false,
    }
}
