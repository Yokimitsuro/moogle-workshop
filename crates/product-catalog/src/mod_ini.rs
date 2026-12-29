//! The `mod.ini` of a mod of 358/2 Days: `key = value` lines.

use crate::text::{clean_text, decode_text};

pub const MOD_INI: &str = "mod.ini";
pub const MAX_MOD_INI_BYTES: u64 = 256 * 1024;

/// What the author wrote about a mod.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ModIni {
    pub name: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
}

impl ModIni {
    #[must_use]
    pub fn read(bytes: &[u8]) -> Self {
        let mut found = Self::default();
        for line in decode_text(bytes).lines().map(str::trim) {
            let Some((key, value)) = line.split_once('=').filter(|_| !line.starts_with('#')) else {
                continue;
            };
            match key.trim() {
                "name" => found.name = clean_text(value, 64).or(found.name),
                "author" => found.author = clean_text(value, 256),
                "description" => found.description = clean_text(value, 4096),
                _ => (),
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_author_wrote() {
        let text = b"\xef\xbb\xbf# name = no\nid = a.b\n name = Cloud = Strife \r\nauthor =\n";
        let expected = ModIni {
            name: Some("Cloud = Strife".into()),
            ..ModIni::default()
        };
        assert_eq!(ModIni::read(text), expected);
        assert_eq!(ModIni::read(b"nothing here"), ModIni::default());
    }
}
