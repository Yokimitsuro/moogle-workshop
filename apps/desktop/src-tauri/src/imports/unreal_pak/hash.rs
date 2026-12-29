//! Reads a file, and fails if its size is not the expected one.

use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

/// `offset` is what was read before this file, for the progress.
pub(super) fn hash_reader<R: Read>(
    mut reader: R,
    expected_size: u64,
    offset: u64,
    total: u64,
    progress: &dyn Fn(u64, u64),
) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut size = 0_u64;
    let mut buffer = [0_u8; 256 * 1024];
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        size = size
            .checked_add(count as u64)
            .ok_or("PAK source size overflowed.")?;
        if size > expected_size {
            return Err("A PAK source changed while it was being inspected.".into());
        }
        hasher.update(&buffer[..count]);
        progress(offset + size, total);
    }
    if size != expected_size {
        return Err("A PAK source changed while it was being inspected.".into());
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub(in crate::imports) fn hash_file(path: &Path) -> Result<String, String> {
    let size = fs::metadata(path).map_err(|error| error.to_string())?.len();
    hash_reader(
        File::open(path).map_err(|error| error.to_string())?,
        size,
        0,
        size,
        &|_, _| {},
    )
}
