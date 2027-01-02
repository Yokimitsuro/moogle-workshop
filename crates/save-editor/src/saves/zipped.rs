//! Saves inside a `.zip`, such as the copies that are made on a Nintendo Switch. The path of one of
//! them goes on after the one of the `.zip`.

use std::fs::{self, File};
use std::io::{self, Cursor, Read, Write as _};
use std::path::{Path, PathBuf};
use zip::write::{SimpleFileOptions, ZipWriter};
use zip::{ZipArchive, result::ZipError};

use super::source::{LARGEST_FILE, is_old_copy};
use crate::archive::Archive;
use crate::error::{At as _, EditError, Result};

/// A game has one file, and a copy has a few more.
const MOST_FILES: usize = 1_000;

pub(super) fn is_zip(path: &Path) -> bool {
    let mut start = [0; 4];
    let file = File::open(path).and_then(|mut file| file.read_exact(&mut start));
    file.is_ok() && start == *b"PK\x03\x04"
}

/// The `.zip` of a path, and the place inside it.
pub(super) fn split(path: &Path) -> Option<(&Path, &Path)> {
    let zip = path.ancestors().skip(1).find(|folder| folder.is_file())?;
    Some((zip, path.strip_prefix(zip).ok()?))
}

fn explain(error: ZipError) -> io::Error {
    match error {
        ZipError::Io(error) => error,
        other => io::Error::other(other),
    }
}

fn open(zip: &Path) -> Result<ZipArchive<File>> {
    let file = File::open(zip).at(zip)?;
    let archive = ZipArchive::new(file).map_err(explain).at(zip)?;
    let is_small = fs::metadata(zip).at(zip)?.len() <= LARGEST_FILE && archive.len() <= MOST_FILES;
    is_small
        .then_some(archive)
        .ok_or_else(|| EditError::NoSaves(zip.to_owned()))
}

/// The files that can have the saves of a game.
pub(super) fn lists(zip: &Path) -> Result<Vec<PathBuf>> {
    let mut archive = open(zip)?;
    let mut found = Vec::new();
    for index in 0..archive.len() {
        // One that cannot be read, or whose name goes out of its folder, is not a save.
        let Ok(file) = archive.by_index(index) else {
            continue;
        };
        let (name, length) = (file.enclosed_name(), file.size());
        let can_be = length <= LARGEST_FILE && Archive::can_be_list(file, length).unwrap_or(false);
        if let Some(name) = name.filter(|name| can_be && !is_old_copy(name)) {
            found.push(zip.components().chain(name.components()).collect());
        }
    }
    Ok(found)
}

fn index_of(archive: &mut ZipArchive<File>, name: &Path) -> Option<usize> {
    (0..archive.len()).find(|index| {
        let file = archive.by_index_raw(*index);
        file.is_ok_and(|file| file.enclosed_name().as_deref() == Some(name))
    })
}

pub(super) fn read(zip: &Path, name: &Path) -> Result<Vec<u8>> {
    let mut archive = open(zip)?;
    let index = index_of(&mut archive, name).ok_or(EditError::NoSlot)?;
    let file = archive.by_index(index).map_err(explain).at(zip)?;
    let mut data = Vec::new();
    file.take(LARGEST_FILE).read_to_end(&mut data).at(zip)?;
    Ok(data)
}

/// The same `.zip` with another content in one of its files. The others are not even opened.
pub(super) fn replace(zip: &Path, name: &Path, data: &[u8]) -> Result<Vec<u8>> {
    let mut archive = open(zip)?;
    let changed = index_of(&mut archive, name).ok_or(EditError::NoSlot)?;
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut copy = || {
        for index in 0..archive.len() {
            let file = archive.by_index_raw(index)?;
            if index == changed {
                let options = SimpleFileOptions::default()
                    .compression_method(file.compression())
                    .last_modified_time(file.last_modified().unwrap_or_default());
                writer.start_file(file.name(), options)?;
                writer.write_all(data)?;
            } else {
                writer.raw_copy_file(file)?;
            }
        }
        Ok(())
    };
    copy().map_err(explain).at(zip)?;
    Ok(writer.finish().map_err(explain).at(zip)?.into_inner())
}
