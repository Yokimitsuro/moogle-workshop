//! The names of the decks in both Chain of Memories. The player can change them, and each region
//! writes them with its own letters.

use super::wide;
use crate::bytes::{part, put, u16_at};

const COUNT: usize = 3;
const LENGTH: usize = 20;
/// The most letters that the games let the player write.
const MOST: usize = 8;

/// Where the names are.
pub(super) struct Decks {
    pub(super) first: usize,
    pub(super) next: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Letters {
    /// The ones of Europe, and of America on PlayStation 2.
    OneByte,
    /// The ones of America on Game Boy Advance.
    TwoBytes,
    Japanese,
}

impl Letters {
    fn read(self, name: &[u8]) -> Option<String> {
        let mut letters = String::new();
        let mut at = 0;
        loop {
            let byte = name.get(at).copied().unwrap_or_default();
            let (letter, length) = match self {
                Self::TwoBytes => {
                    let number = u16_at(name, at).unwrap_or_default();
                    (char::from_u32(number.into())?, 2)
                }
                // The first bytes are also there on their own.
                Self::Japanese if byte >= 0x80 => (wide::letter_of([byte, *name.get(at + 1)?])?, 2),
                _ => (char::from(byte), 1),
            };
            if letter == '\0' {
                return Some(letters);
            }
            letters.push(letter);
            at += length;
        }
    }

    /// None when this region does not have one of the letters.
    fn write(self, name: &str) -> Option<Vec<u8>> {
        let letters = name.chars().take(MOST);
        if self == Self::OneByte {
            return letters.map(|letter| u8::try_from(letter).ok()).collect();
        }
        let letters: String = letters.map(plain).collect();
        if self == Self::Japanese {
            return wide::write(&letters);
        }
        let pairs = letters.bytes().flat_map(|letter| [letter, 0]);
        letters.is_ascii().then(|| pairs.collect())
    }
}

/// Only the games of Europe have letters with accents.
fn plain(letter: char) -> char {
    match letter {
        'À'..='Å' => 'A',
        'Ç' => 'C',
        'È'..='Ë' => 'E',
        'Ì'..='Ï' => 'I',
        'Ñ' => 'N',
        'Ò'..='Ö' => 'O',
        'Ù'..='Ü' => 'U',
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        other => other,
    }
}

impl Decks {
    pub(super) fn names<'a>(&self, data: &'a [u8]) -> Option<Vec<&'a [u8]>> {
        self.places().map(|at| part(data, at, LENGTH)).collect()
    }

    /// Writes the same names with the letters of another region. One that cannot be written there gets
    /// the name that the game gives to a new deck.
    pub(super) fn write_as(&self, data: &mut [u8], from: Letters, to: Letters) -> Option<()> {
        if from == to {
            return Some(());
        }
        let names = self
            .names(data)?
            .into_iter()
            .zip(1..)
            .map(|(name, number)| {
                let same = from.read(name).and_then(|name| to.write(&name));
                same.or_else(|| to.write(&format!("Deck {number}")))
            });
        let names: Vec<_> = names.collect::<Option<_>>()?;
        self.places().zip(names).try_for_each(|(at, mut name)| {
            name.resize(LENGTH, 0);
            put(data, at, &name)
        })
    }

    fn places(&self) -> impl Iterator<Item = usize> {
        (0..COUNT).map(|index| self.first + index * self.next)
    }
}

#[cfg(test)]
mod tests {
    use super::Letters::{Japanese, OneByte, TwoBytes};
    use super::*;

    const DECKS: Decks = Decks { first: 2, next: 32 };

    fn save(names: [&[u8]; COUNT]) -> Vec<u8> {
        let mut data = vec![7; 100];
        for (at, name) in DECKS.places().zip(names) {
            put(&mut data, at, &[0; LENGTH]).unwrap();
            put(&mut data, at, name).unwrap();
        }
        data
    }

    #[test]
    fn the_names_go_to_the_letters_of_each_region() {
        let same = [
            (OneByte, save([b"Deck 1", b"Fire", b""])),
            (
                TwoBytes,
                save([b"D\0e\0c\0k\0 \x001\0", b"F\0i\0r\0e\0", b""]),
            ),
            (
                Japanese,
                save([
                    b"\x82\x63\x82\x85\x82\x83\x82\x8B\x81\x40\x82\x50",
                    b"\x82\x65\x82\x89\x82\x92\x82\x85",
                    b"",
                ]),
            ),
        ];
        for (from, save) in &same {
            for (to, expected) in &same {
                let mut data = save.clone();
                DECKS.write_as(&mut data, *from, *to).unwrap();
                assert_eq!(data, *expected, "{from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn a_name_that_the_other_region_cannot_write_gets_a_new_one() {
        // `デッキ 1`, `炎`, and one with letters and numbers of the two kinds.
        let mut data = save([
            b"\x83\x66\x83\x62\x83\x4C 1",
            b"\x89\x8A",
            b"\x82\x60\x82\x61 7",
        ]);
        DECKS.write_as(&mut data, Japanese, OneByte).unwrap();
        assert_eq!(data, save([b"Deck 1", b"Deck 2", b"AB 7"]));
    }

    #[test]
    fn the_accents_and_what_does_not_fit_are_left_out() {
        let names: [&[u8]; COUNT] = [b"\xC9p\xE9e", b"A very long name", b"\x80"];
        let mut data = save(names);
        DECKS.write_as(&mut data, OneByte, TwoBytes).unwrap();
        let expected: [&[u8]; COUNT] = [
            b"E\0p\0e\0e\0",
            b"A\0 \0v\0e\0r\0y\0 \0l\0",
            b"D\0e\0c\0k\0 \x003\0",
        ];
        assert_eq!(data, save(expected));
        let mut data = vec![1; 60];
        let written = DECKS.write_as(&mut data, OneByte, Japanese);
        assert_eq!((written, data), (None, vec![1; 60]));
    }
}
