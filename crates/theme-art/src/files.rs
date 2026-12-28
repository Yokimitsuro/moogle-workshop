//! Reads small files, and keeps the pictures for the next time.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use crate::error::{ArtError, Result};

const MAX_FILE: u64 = 4 * 1024 * 1024;

pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>> {
    read_all(File::open(path)?)
}

pub(crate) fn read_all(input: impl Read) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_FILE {
        return Err(ArtError::Invalid("picture file size"));
    }
    Ok(bytes)
}

pub(crate) fn save(bytes: &[u8], cache: &Path, destination: &Path) -> Result<()> {
    std::fs::create_dir_all(cache)?;
    let mut temporary = tempfile::NamedTempFile::new_in(cache)?;
    temporary.write_all(bytes)?;
    temporary
        .persist(destination)
        .map_err(|error| error.error)?;
    Ok(())
}
