//! Copies data in blocks, so that a large file does not fill the memory.

use crate::error::ArcError;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

const BUFFER_BYTES: usize = 64 * 1024;

pub(crate) fn check_cancel(cancelled: &impl Fn() -> bool) -> Result<(), ArcError> {
    if cancelled() {
        Err(ArcError::Cancelled)
    } else {
        Ok(())
    }
}

pub(crate) fn copy(
    input: &mut impl Read,
    output: &mut impl Write,
    mut remaining: u64,
    cancelled: &impl Fn() -> bool,
) -> Result<(), ArcError> {
    let mut buffer = [0; BUFFER_BYTES];
    while remaining != 0 {
        check_cancel(cancelled)?;
        let size = remaining.min(BUFFER_BYTES as u64) as usize;
        input.read_exact(&mut buffer[..size])?;
        output.write_all(&buffer[..size])?;
        remaining -= size as u64;
    }
    Ok(())
}

/// The same, and returns the digest of the data.
pub(crate) fn copy_hashed(
    input: &mut impl Read,
    output: &mut impl Write,
    length: u64,
    cancelled: &impl Fn() -> bool,
) -> Result<[u8; 32], ArcError> {
    let mut output = Hashed {
        output,
        digest: Sha256::new(),
    };
    copy(input, &mut output, length, cancelled)?;
    Ok(output.digest.finalize().into())
}

struct Hashed<'a, Output> {
    output: &'a mut Output,
    digest: Sha256,
}

impl<Output: Write> Write for Hashed<'_, Output> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.output.write(bytes)?;
        self.digest.update(&bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.output.flush()
    }
}
