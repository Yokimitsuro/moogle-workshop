//! Copies files without ever leaving half of one.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;
use tempfile::NamedTempFile;

use crate::error::{At as _, SavesError};

const BUFFER: usize = 256 * 1024;

/// `None` when there is no file.
pub(crate) fn hash(path: &Path) -> Result<Option<String>, SavesError> {
    match File::open(path) {
        Ok(file) => read(file, &mut io::sink()).at(path).map(Some),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).at(path),
    }
}

fn read(mut from: File, to: &mut impl Write) -> io::Result<String> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0; BUFFER];
    loop {
        let count = from.read(&mut buffer)?;
        if count == 0 {
            return Ok(format!("{:x}", hash.finalize()));
        }
        hash.update(&buffer[..count]);
        to.write_all(&buffer[..count])?;
    }
}

/// Copies a file and reads the copy again. Returns what it has.
pub(crate) fn copy(from: &Path, to: &Path) -> Result<String, SavesError> {
    let source = File::open(from).at(from)?;
    let date = source.metadata().and_then(|file| file.modified());
    let hash_of_source = replace(to, |file| {
        let hash = read(source, file)?;
        if let Ok(date) = date {
            file.set_modified(date)?;
        }
        Ok(hash)
    })?;
    if hash(to)?.as_ref() != Some(&hash_of_source) {
        return Err(SavesError::Damaged(to.to_owned()));
    }
    Ok(hash_of_source)
}

pub(crate) fn write_json(path: &Path, value: &impl Serialize) -> Result<(), SavesError> {
    let text = serde_json::to_vec_pretty(value)?;
    replace(path, |file| file.write_all(&text))
}

/// The new file takes the place of the old one only when it is complete.
fn replace<T>(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<T>,
) -> Result<T, SavesError> {
    let folder = path.parent().unwrap_or(path);
    let publish = || {
        fs::create_dir_all(folder)?;
        let mut file = NamedTempFile::new_in(folder)?;
        let written = write(file.as_file_mut())?;
        file.as_file().sync_all()?;
        file.persist(path).map_err(|error| error.error)?;
        Ok(written)
    };
    publish().at(path)
}

pub(crate) fn remove(path: &Path) -> Result<(), SavesError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error).at(path),
        _ => Ok(()),
    }
}

/// The names of what is inside a folder. None when there is no folder.
pub(crate) fn names(folder: &Path) -> Result<Vec<String>, SavesError> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.at(folder)?,
    };
    let names = entries.map(|entry| Ok(entry?.file_name().into_string().ok()));
    let names: io::Result<Vec<_>> = names.collect();
    Ok(names.at(folder)?.into_iter().flatten().collect())
}
