//! The encrypted Unity files of Melody of Memory.
//!
//! They need the password of the game, which the person must have. It is not here.

use aes::Aes128;
use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockDecryptMut as _, BlockEncryptMut as _, KeyIvInit as _};
use sha2::{Digest as _, Sha256};
use std::fmt;
use thiserror::Error;

/// How every Unity file begins.
const UNITY: &[u8] = b"UnityFS\0";
const HEADER: usize = 32;
const BLOCK: usize = 16;
const ITERATIONS: u32 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Error {
    #[error("this is not a key")]
    NotAKey,
    #[error("this is not the key of the game")]
    WrongKey,
}

#[derive(Clone)]
pub struct Password(Vec<u8>);

/// The password never appears in a message.
impl fmt::Debug for Password {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Password")
    }
}

impl Password {
    /// It can be the text itself, or its bytes in hexadecimal, because some letters are hard to
    /// write.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::NotAKey);
        }
        Ok(Self(from_hex(text).unwrap_or_else(|| text.into())))
    }

    fn key(&self, salt: &[u8]) -> [u8; BLOCK] {
        pbkdf2::pbkdf2_hmac_array::<sha1::Sha1, BLOCK>(&self.0, salt, ITERATIONS)
    }
}

/// Only when it is a text, so that a password with numbers is not taken for another thing.
fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digits = text.strip_prefix("0x").unwrap_or(text);
    if digits.len() < BLOCK * 2 || !digits.len().is_multiple_of(2) || !digits.is_ascii() {
        return None;
    }
    let bytes = (0..digits.len()).step_by(2);
    let bytes: Vec<u8> = bytes
        .map(|start| u8::from_str_radix(&digits[start..start + 2], 16).ok())
        .collect::<Option<_>>()?;
    std::str::from_utf8(&bytes).is_ok().then_some(bytes)
}

/// Whether a Unity file can be read without the password.
#[must_use]
pub fn is_open(bytes: &[u8]) -> bool {
    bytes.starts_with(UNITY)
}

pub fn decrypt(mut bytes: Vec<u8>, password: &Password) -> Result<Vec<u8>, Error> {
    let (header, contents) = bytes
        .split_first_chunk_mut::<HEADER>()
        .ok_or(Error::WrongKey)?;
    let (salt, start) = split(header);
    let decryptor = cbc::Decryptor::<Aes128>::new(&password.key(&salt).into(), &start.into());
    let opened = decryptor.decrypt_padded_mut::<Pkcs7>(contents);
    let size = opened
        .ok()
        .filter(|contents| is_open(contents))
        .ok_or(Error::WrongKey)?
        .len();
    bytes.truncate(HEADER + size);
    bytes.drain(..HEADER);
    Ok(bytes)
}

/// The same file always gives the same result.
#[must_use]
pub fn encrypt(mut bytes: Vec<u8>, password: &Password) -> Vec<u8> {
    let mut header = [0; HEADER];
    header.copy_from_slice(&Sha256::digest(&bytes));
    let (salt, start) = split(&header);
    let encryptor = cbc::Encryptor::<Aes128>::new(&password.key(&salt).into(), &start.into());
    // There is always something after the contents, which says where they end.
    let extra = BLOCK - bytes.len() % BLOCK;
    bytes.resize(bytes.len() + extra, extra as u8);
    let (blocks, _) = bytes.as_chunks_mut::<BLOCK>();
    encrypt_blocks(encryptor, blocks);
    bytes.splice(..0, header);
    bytes
}

fn encrypt_blocks(mut encryptor: cbc::Encryptor<Aes128>, blocks: &mut [[u8; BLOCK]]) {
    for block in blocks {
        encryptor.encrypt_block_mut(block.into());
    }
}

/// The salt is in the first and the last quarters. The other two, in reverse order, are where the
/// encryption starts.
fn split(header: &[u8; HEADER]) -> ([u8; BLOCK], [u8; BLOCK]) {
    let join = |first: usize, second: usize| {
        let mut joined = [0; BLOCK];
        joined[..8].copy_from_slice(&header[first..first + 8]);
        joined[8..].copy_from_slice(&header[second..second + 8]);
        joined
    };
    (join(0, 24), join(16, 8))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN: [u8; 32] = [
        0x28, 0x24, 0xca, 0xcd, 0x64, 0x16, 0xfe, 0x76, 0xdb, 0x16, 0x0e, 0x51, 0xe4, 0x10, 0xaf,
        0xb3, 0xa3, 0xc0, 0x31, 0x5c, 0x87, 0xd8, 0x32, 0xf5, 0x32, 0x04, 0x85, 0xd5, 0x57, 0x87,
        0x8c, 0x7b,
    ];

    fn password() -> Password {
        Password::parse("ひみつ").unwrap()
    }

    #[test]
    fn a_file_is_the_same_after_closing_and_opening_it() {
        for size in [0, 1, 15, 16, 1_000] {
            let mut file = UNITY.to_vec();
            file.extend((0..size).map(|number| number as u8));
            let closed = encrypt(file.clone(), &password());
            assert!(!is_open(&closed));
            assert!(closed.len().is_multiple_of(BLOCK));
            assert_eq!(closed, encrypt(file.clone(), &password()));
            assert_eq!(decrypt(closed, &password()).unwrap(), file);
        }
    }

    /// Made with another program.
    #[test]
    fn the_files_are_like_the_ones_of_the_game() {
        let header: Vec<u8> = (0..32).collect();
        let mut file = header;
        file.extend(KNOWN);
        let opened = decrypt(file, &password()).unwrap();
        assert_eq!(opened, b"UnityFS\0some contents");
    }

    #[test]
    fn another_password_or_another_file_is_told() {
        let closed = encrypt(b"UnityFS\0text".to_vec(), &password());
        let other = Password::parse("otra").unwrap();
        assert_eq!(decrypt(closed.clone(), &other), Err(Error::WrongKey));
        for damaged in [&closed[..31], &closed[..40], b""] {
            assert_eq!(decrypt(damaged.to_vec(), &password()), Err(Error::WrongKey));
        }
        let not_unity = encrypt(b"something else".to_vec(), &password());
        assert_eq!(decrypt(not_unity, &password()), Err(Error::WrongKey));
    }

    #[test]
    fn the_password_can_be_written_in_two_ways() {
        let text = "ひみつのことば";
        let hex: String = text.bytes().map(|byte| format!("{byte:02x}")).collect();
        for same in [&hex, &format!(" 0x{} ", hex.to_uppercase())] {
            assert_eq!(Password::parse(same).unwrap().0, text.as_bytes());
        }
        assert_eq!(Password::parse("abcdef").unwrap().0, b"abcdef");
        assert_eq!(Password::parse(" ").unwrap_err(), Error::NotAKey);
        assert_eq!(format!("{:?}", password()), "Password");
    }
}
