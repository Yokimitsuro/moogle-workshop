//! Reads, copies and publishes files, checking what they have.

use crate::disk::paths::{is_missing, node};
use crate::disk::{MAX_FILE, Observer, emit, sync_directory};
use crate::{InstallError, InstallEvent};
use moogle_domain::Digest;
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use tempfile::NamedTempFile;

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
    // The extra byte shows whether the file grew meanwhile.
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
        Err(error) if is_missing(&error) => Ok(None),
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

/// Copies a file to a temporary one in `parent`, if it is the expected one.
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
    // The caller checks the file again once it is in its place.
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
