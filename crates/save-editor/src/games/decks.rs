//! The names of the decks in both Chain of Memories. The player can change them, and each region
//! writes them with its own letters.

use crate::bytes::{part, put};

const COUNT: usize = 3;
const LENGTH: usize = 20;

/// Where the names are.
pub(super) struct Decks {
    pub(super) first: usize,
    pub(super) next: usize,
}

#[derive(Debug, PartialEq, Eq)]
enum Letters {
    OneByte,
    TwoBytes,
    Japanese,
}

impl Letters {
    fn of(names: &[&[u8]]) -> Self {
        let has_zero_inside = |name: &&[u8]| {
            let mut rest = name.iter().skip_while(|byte| **byte != 0);
            rest.any(|byte| *byte != 0)
        };
        if names.iter().any(has_zero_inside) {
            Self::TwoBytes
        } else if names
            .iter()
            .any(|name| matches!(name.first(), Some(0x80..)))
        {
            Self::Japanese
        } else {
            Self::OneByte
        }
    }
}

impl Decks {
    /// A game of another region would show strange letters, so there the decks leave the names that
    /// they had.
    pub(super) fn keep_names(&self, data: &mut [u8], old: &[u8]) -> Option<()> {
        let names = self.names(old)?;
        if Letters::of(&self.names(data)?) == Letters::of(&names) {
            return Some(());
        }
        let mut places = self.places().zip(names);
        places.try_for_each(|(at, name)| put(data, at, name))
    }

    fn places(&self) -> impl Iterator<Item = usize> {
        (0..COUNT).map(|index| self.first + index * self.next)
    }

    fn names<'a>(&self, data: &'a [u8]) -> Option<Vec<&'a [u8]>> {
        self.places().map(|at| part(data, at, LENGTH)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECKS: Decks = Decks { first: 2, next: 32 };
    const AMERICA: [&[u8]; COUNT] = [b"D\0e\0c\0k\0 \x001\0", b"A\0", b"B\0"];
    const EUROPE: [&[u8]; COUNT] = [b"Baraja 1", b"Baraja 2", b"Fuego"];
    const JAPAN: [&[u8]; COUNT] = [b"\x83\x66\x83\x62\x83\x4C\x82\x50", b"2", b"3"];

    fn save(names: [&[u8]; COUNT], other: u8) -> Vec<u8> {
        let mut data = vec![other; 100];
        for (at, name) in DECKS.places().zip(names) {
            put(&mut data, at, &[0; LENGTH]).unwrap();
            put(&mut data, at, name).unwrap();
        }
        data
    }

    #[test]
    fn only_the_names_with_other_letters_stay() {
        for (index, names) in [AMERICA, EUROPE, JAPAN].into_iter().enumerate() {
            for (other, old) in [AMERICA, EUROPE, JAPAN].into_iter().enumerate() {
                let mut data = save(names, 7);
                DECKS.keep_names(&mut data, &save(old, 9)).unwrap();
                let expected = if index == other { names } else { old };
                assert_eq!(data, save(expected, 7), "{index} over {other}");
            }
        }
        let mine: [&[u8]; COUNT] = [b"Deck 1", b"Deck 2", b"Deck 3"];
        let mut data = save(EUROPE, 7);
        DECKS.keep_names(&mut data, &save(mine, 9)).unwrap();
        assert_eq!(data, save(EUROPE, 7));
    }

    #[test]
    fn a_save_that_is_too_short_is_not_changed() {
        let mut data = vec![1; 60];
        let kept = DECKS.keep_names(&mut data, &save(JAPAN, 9));
        assert_eq!((kept, data), (None, vec![1; 60]));
    }
}
