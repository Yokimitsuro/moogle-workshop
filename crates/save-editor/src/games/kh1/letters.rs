//! The letters of the names that the list of KH1 shows. PlayStation 2 has the wide ones of Japan,
//! and the other consoles have their own.

use crate::games::wide;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Letters {
    Own,
    Wide,
}

impl Letters {
    /// The ones of a name that the game wrote.
    pub(super) fn of(name: &[u8]) -> Self {
        match name.first() {
            Some(0x81..=0x9F) => Self::Wide,
            _ => Self::Own,
        }
    }

    /// The same name with these letters. None when it has one that is not known.
    pub(super) fn take(self, name: &[u8]) -> Option<Vec<u8>> {
        let other = Self::of(name);
        if self == other {
            return Some(name.to_vec());
        }
        self.write(&other.read(name)?)
    }

    pub(super) fn read(self, name: &[u8]) -> Option<String> {
        match self {
            Self::Own => name.iter().map(|byte| own(*byte)).collect(),
            Self::Wide => wide::read(name),
        }
    }

    pub(super) fn write(self, name: &str) -> Option<Vec<u8>> {
        let byte = |letter| (1..=u8::MAX).find(|byte| own(*byte) == Some(letter));
        match self {
            Self::Own => name.chars().map(byte).collect(),
            Self::Wide => wide::write(name),
        }
    }
}

fn own(byte: u8) -> Option<char> {
    Some(match byte {
        0x01 => ' ',
        0x21..=0x2A => char::from(byte - 0x21 + b'0'),
        0x2B..=0x44 => char::from(byte - 0x2B + b'A'),
        0x45..=0x5E => char::from(byte - 0x45 + b'a'),
        0xED => 'í',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::Letters::{Own, Wide};
    use super::*;

    const AWAKENING: &[u8] = b"\x82\x60\x82\x97\x82\x81\x82\x8B\x82\x85\x82\x8E";

    #[test]
    fn a_name_can_go_from_one_to_the_other() {
        let own = b"\x2B\x5B\x45\x4F\x49\x52";
        assert_eq!((Letters::of(AWAKENING), Letters::of(own)), (Wide, Own));
        assert_eq!(Wide.read(AWAKENING).as_deref(), Some("Awaken"));
        assert_eq!(Own.take(AWAKENING).as_deref(), Some(&own[..]));
        assert_eq!(Wide.take(own).as_deref(), Some(AWAKENING));
        for letters in [Own, Wide] {
            let text = "100 Acre Wood";
            let bytes = letters.write(text).unwrap();
            assert_eq!(Letters::of(&bytes), letters);
            assert_eq!(letters.read(&bytes).as_deref(), Some(text));
        }
    }

    #[test]
    fn a_name_with_other_letters_only_stays_where_it_is() {
        let japanese = b"\x82\xDF\x82\xB4\x82\xDF";
        assert!(wide::are_japanese(japanese) && !wide::are_japanese(AWAKENING));
        assert_eq!(Wide.take(japanese).as_deref(), Some(&japanese[..]));
        assert_eq!(Own.take(japanese), None);
        assert_eq!(Wide.write("Merlín"), None);
        assert_eq!(Wide.read(b"\x82"), None);
    }
}
