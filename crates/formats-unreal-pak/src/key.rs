//! The key of a game: 32 bytes, that people write in several ways.

use aes::Aes256;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecrypt as _, KeyInit as _};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use std::fmt;

use crate::error::{Error, Result};

const SIZE: usize = 32;
pub(crate) const BLOCK: usize = 16;

#[derive(Clone)]
pub struct Key(Aes256);

/// The key never appears in a message.
impl fmt::Debug for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Key")
    }
}

impl Key {
    /// It can be hexadecimal, with or without `0x`; Base64; or 32 letters.
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim();
        let digits = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"));
        let bytes = from_hex(digits.unwrap_or(text))
            .or_else(|| STANDARD.decode(text).ok())
            .filter(|bytes| bytes.len() == SIZE)
            .or_else(|| (text.len() == SIZE).then(|| text.as_bytes().to_vec()))
            .ok_or(Error::NotAKey)?;
        Ok(Self(Aes256::new(GenericArray::from_slice(&bytes))))
    }

    /// The length must be a multiple of 16.
    pub(crate) fn decrypt(&self, bytes: &mut [u8]) {
        for block in bytes.as_chunks_mut::<BLOCK>().0 {
            self.0.decrypt_block(GenericArray::from_mut_slice(block));
        }
    }

    #[cfg(test)]
    pub(crate) fn encrypt(&self, bytes: &mut Vec<u8>) {
        use aes::cipher::BlockEncrypt as _;
        bytes.resize(bytes.len().next_multiple_of(BLOCK), 0);
        for block in bytes.as_chunks_mut::<BLOCK>().0 {
            self.0.encrypt_block(GenericArray::from_mut_slice(block));
        }
    }
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() != SIZE * 2 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|start| u8::from_str_radix(&text[start..start + 2], 16).ok())
        .collect()
}
