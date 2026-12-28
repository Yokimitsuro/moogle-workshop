//! Numbers and names inside a record. The lowest byte always goes first.

use crate::error::ListPatchError;

pub(crate) fn cancelled(cancel: &impl Fn() -> bool) -> Result<(), ListPatchError> {
    if cancel() {
        Err(ListPatchError::Cancelled)
    } else {
        Ok(())
    }
}

/// A number that the tables store.
pub(crate) trait Number {
    fn store(self, bytes: &mut [u8]);
}

macro_rules! numbers {
    ($($number:ty),*) => {
        $(impl Number for $number {
            fn store(self, bytes: &mut [u8]) {
                let value = self.to_le_bytes();
                bytes[..value.len()].copy_from_slice(&value);
            }
        })*
    };
}

numbers!(u8, i8, u16, i16, u32, i32, f32);

/// Writes a value, or leaves the bytes as they are when there is none.
pub(crate) fn put<T: Number>(record: &mut [u8], offset: usize, value: Option<T>) {
    if let Some(value) = value {
        value.store(&mut record[offset..]);
    }
}

pub(crate) fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

pub(crate) fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("four bytes"))
}

pub(crate) fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    value.store(&mut bytes[offset..]);
}

pub(crate) fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    value.store(&mut bytes[offset..]);
}

/// Space for a file name, with zeros after it.
const FILE_NAME_BYTES: usize = 32;

pub(crate) fn check_file_name(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() >= FILE_NAME_BYTES {
        return Err("FileName must contain between 1 and 31 bytes".into());
    }
    if !value.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) {
        return Err("FileName must contain printable ASCII only".into());
    }
    Ok(())
}

pub(crate) fn put_file_name(record: &mut [u8], offset: usize, value: Option<&str>) {
    if let Some(value) = value {
        record[offset..offset + FILE_NAME_BYTES].fill(0);
        record[offset..offset + value.len()].copy_from_slice(value.as_bytes());
    }
}

pub(crate) fn set_flag(flags: &mut u16, bit: u16, value: Option<bool>) {
    match value {
        Some(true) => *flags |= bit,
        Some(false) => *flags &= !bit,
        None => (),
    }
}
