//! Finds the table of names inside the file.

use crate::error::ArdResourceError;
use crate::patch::MAX_ARD_BYTES;

pub(crate) const ENTRY_COUNT: usize = 32;
pub(crate) const OFFSET_COUNT: usize = ENTRY_COUNT + 1;
const HEADER_BYTES: usize = 4 + OFFSET_COUNT * 4;
const RESOURCE_ENTRY: usize = 5;
pub(crate) const NAME_BYTES: usize = 0x20;

fn u32_at(bytes: &[u8], offset: usize) -> usize {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("fixed field")) as usize
}

pub(crate) fn resource_range(bytes: &[u8]) -> Result<std::ops::Range<usize>, ArdResourceError> {
    if bytes.len() > MAX_ARD_BYTES {
        return Err(ArdResourceError::Limit);
    }
    if bytes.len() < HEADER_BYTES || u32_at(bytes, 0) != ENTRY_COUNT {
        return Err(ArdResourceError::Invalid("header"));
    }
    let offsets: Vec<_> = (0..OFFSET_COUNT)
        .map(|index| u32_at(bytes, 4 + index * 4))
        .collect();
    if offsets[0] < HEADER_BYTES {
        return Err(ArdResourceError::Invalid("first offset"));
    }
    for pair in offsets.windows(2).take(ENTRY_COUNT) {
        if pair[0] > pair[1] {
            return Err(ArdResourceError::Invalid("descending offsets"));
        }
    }
    if offsets.iter().any(|offset| *offset > bytes.len()) {
        return Err(ArdResourceError::Invalid("offset outside file"));
    }
    let start = offsets[RESOURCE_ENTRY];
    let end = offsets[RESOURCE_ENTRY + 1];
    let length = end
        .checked_sub(start)
        .ok_or(ArdResourceError::Invalid("resource range"))?;
    if end > bytes.len() || length == 0 || length % NAME_BYTES != 0 {
        return Err(ArdResourceError::Invalid("resource table"));
    }
    Ok(start..end)
}
