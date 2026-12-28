//! The names of the files: up to 16 letters.

use crate::error::ArcError;

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 16
        && name.bytes().all(|byte| byte.is_ascii_graphic())
        && !name.contains(['/', '\\'])
        && !matches!(name, "." | "..")
}

pub(crate) fn read(raw: &[u8; 16]) -> Result<String, ArcError> {
    let length = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
    if length == 0
        || !raw[..length].iter().all(u8::is_ascii_graphic)
        || raw[..length].contains(&b'/')
        || raw[..length].contains(&b'\\')
        || raw[length..].iter().any(|byte| *byte != 0)
    {
        return Err(ArcError::Invalid("entry name"));
    }
    String::from_utf8(raw[..length].to_vec()).map_err(|_| ArcError::Invalid("entry name"))
}

pub(crate) fn write(name: &str) -> Result<[u8; 16], ArcError> {
    if !valid_name(name) {
        return Err(ArcError::Selector);
    }
    let mut raw = [0_u8; 16];
    raw[..name.len()].copy_from_slice(name.as_bytes());
    Ok(raw)
}
