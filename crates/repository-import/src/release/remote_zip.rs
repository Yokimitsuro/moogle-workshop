//! The ZIP files of a release. Their list of files is read without downloading them.

use moogle_product_catalog::has_loose_files;
use moogle_source_download::{ReleaseError, ReleaseFile, Releases, RemoteFile};
use std::io::{self, ErrorKind};
use zip::ZipArchive;
use zip::result::ZipError;

use super::contents::place;
use super::directory::Directory;
use super::fetch::PAUSE;
use crate::archive::{Entry, checked_entries};
use crate::error::ImportError;

/// Enough for the list of a ZIP with as many files as we accept.
const MAX_DIRECTORY: u64 = 64 * 1024 * 1024;

pub(super) fn is_zip(file: &ReleaseFile) -> bool {
    file.name.to_ascii_lowercase().ends_with(".zip")
}

/// The ZIP and its files, in the order that they have inside.
pub(super) fn open_zip(
    mut remote: RemoteFile<'_>,
    size: u64,
) -> Result<(ZipArchive<RemoteFile<'_>>, Vec<Entry>), ImportError> {
    remote.load_end()?;
    let archive = ZipArchive::new(remote).map_err(read_error)?;
    let start = archive.central_directory_start();
    if size.saturating_sub(start) > MAX_DIRECTORY {
        return Err(ImportError::TooLarge);
    }
    let mut remote = archive.into_inner();
    remote.load_from(start)?;
    let directory = Directory::new(size, remote.end());
    let mut entries = checked_entries(&mut ZipArchive::new(directory)?)?;
    entries.retain(|entry| !entry.is_folder);
    // The ones that go together are downloaded together.
    entries.sort_by_key(|entry| entry.start);
    Ok((ZipArchive::new(remote).map_err(read_error)?, entries))
}

/// Whether a file of a release has anything for a game whose files say where they go. Fails only
/// when nobody can know it, such as without internet.
pub fn is_for_game(
    releases: &dyn Releases,
    file: &ReleaseFile,
    game: &str,
) -> Result<bool, ImportError> {
    // The places of the loose files are the folders of a ZIP.
    if file.check().is_err() || !is_zip(file) && has_loose_files(game) {
        return Ok(false);
    }
    match names(releases, file).and_then(|names| {
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        place(game, &names)
    }) {
        Ok(placed) => Ok(!placed.is_empty()),
        Err(ImportError::Release(error)) if !matches!(error, ReleaseError::Damaged) => {
            Err(error.into())
        }
        Err(_) => Ok(false),
    }
}

/// What a ZIP has inside, or the file itself.
fn names(releases: &dyn Releases, file: &ReleaseFile) -> Result<Vec<String>, ImportError> {
    if !is_zip(file) {
        return Ok(vec![file.name.clone()]);
    }
    let remote = RemoteFile::new(releases, file, PAUSE, &|_| ());
    let (_, entries) = open_zip(remote, file.size)?;
    Ok(entries.into_iter().map(|entry| entry.name).collect())
}

pub(super) fn read_error(error: ZipError) -> ImportError {
    match error {
        ZipError::Io(error) => file_error(error),
        error => ImportError::Zip(error),
    }
}

/// The error can be of the connection, or of a file that is not well.
pub(super) fn file_error(error: io::Error) -> ImportError {
    match error.downcast::<ReleaseError>() {
        Ok(error) => ImportError::Release(error),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::InvalidData | ErrorKind::InvalidInput
            ) =>
        {
            ReleaseError::Damaged.into()
        }
        Err(error) => ImportError::Io(error),
    }
}
