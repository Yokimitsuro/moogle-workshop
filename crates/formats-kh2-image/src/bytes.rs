//! Numbers of the headers.

use crate::error::ImageError;

pub(crate) fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, ImageError> {
    let value = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| ImageError::InvalidImgd("truncated header".into()))?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

pub(crate) fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, ImageError> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| ImageError::InvalidImgd("truncated header".into()))?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

pub(crate) fn put_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

pub(crate) fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}
