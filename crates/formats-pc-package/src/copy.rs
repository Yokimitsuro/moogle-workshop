//! Copies data in blocks, so that a large file does not fill the memory.

use crate::MAX_PACKAGE;
use crate::error::{PackageError, Result};
use sha2::{Digest as _, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};

const MAX_BUFFER_BYTES: u64 = 1024 * 1024;

/// Receives the copied bytes and the total. If it returns `false`, the copy is cancelled.
pub type Control<'a> = dyn FnMut(u64, u64) -> bool + 'a;

pub(crate) fn check(control: &mut Control<'_>, done: u64, total: u64) -> Result<()> {
    if !control(done, total) {
        return Err(PackageError::Cancelled);
    }
    Ok(())
}

/// Copies a part of a file and returns its SHA-256.
pub fn copy_range(
    input: &mut (impl Read + Seek),
    output: &mut impl Write,
    offset: u64,
    length: u64,
    control: &mut Control<'_>,
) -> Result<[u8; 32]> {
    if length > MAX_PACKAGE {
        return Err(PackageError::Limit);
    }
    input.seek(SeekFrom::Start(offset))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; length.clamp(1, MAX_BUFFER_BYTES) as usize];
    let mut done = 0;
    check(control, 0, length)?;
    while done < length {
        let take = (length - done).min(buffer.len() as u64) as usize;
        input.read_exact(&mut buffer[..take])?;
        output.write_all(&buffer[..take])?;
        hasher.update(&buffer[..take]);
        done += take as u64;
        check(control, done, length)?;
    }
    Ok(hasher.finalize().into())
}
