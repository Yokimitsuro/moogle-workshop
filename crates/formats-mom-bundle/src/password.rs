//! The password of the game, as the person writes it.

use std::fmt;

use crate::{BLOCK, Error};

const ITERATIONS: u32 = 1_000;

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

    /// One that nobody writes.
    #[must_use]
    pub fn exact(text: &str) -> Self {
        Self(text.into())
    }

    pub(crate) fn key(&self, salt: &[u8]) -> [u8; BLOCK] {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_can_be_written_in_two_ways() {
        let text = "ひみつのことば";
        let hex: String = text.bytes().map(|byte| format!("{byte:02x}")).collect();
        for same in [&hex, &format!(" 0x{} ", hex.to_uppercase())] {
            assert_eq!(Password::parse(same).unwrap().0, text.as_bytes());
        }
        assert_eq!(Password::parse("abcdef").unwrap().0, b"abcdef");
        assert_eq!(Password::parse(" ").unwrap_err(), Error::NotAKey);
        assert_eq!(
            format!("{:?}", Password::parse("abcdef").unwrap()),
            "Password"
        );
    }
}
