//! Sizes as the packages write them.

use crate::error::{PackageError, Result};

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("fixed field"))
}

/// The game reads the sizes as signed numbers.
pub(crate) fn checked_size(value: u64) -> Result<u32> {
    if value > i32::MAX as u64 {
        return Err(PackageError::Limit);
    }
    Ok(value as u32)
}

/// The space of some data, which is always a multiple of 16.
pub(crate) fn padded(value: u64) -> u64 {
    (value + 15) & !15
}

/// The space of some data. The code is the size of the compressed data, `-1` if it is only
/// encoded or `-2` if it is stored as it is.
pub(crate) fn stored_size(code: i32, decoded: u32) -> Result<u64> {
    match code {
        -2 | -1 => Ok(padded(u64::from(decoded))),
        0.. if code % 16 == 0 => Ok(code as u64),
        _ => Err(PackageError::Invalid("storage code or alignment")),
    }
}
