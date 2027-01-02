//! Kingdom Hearts Birth by Sleep, with and without Final Mix.

use std::ops::RangeInclusive;

use super::{DIFFICULTIES, Game, Names, Summary, name_of};
use crate::bytes::{number, numbers, part, put, size_at, u32_at};
use crate::field::{Field, Section};

/// What is different in each version.
pub(crate) struct Bbs {
    version: u32,
    length: usize,
    /// Where the things of the character are. The next ones are measured from here.
    character: usize,
    is_final_mix: bool,
}

pub(crate) const FINAL_MIX: Bbs = Bbs {
    version: 0x1D,
    length: 0x11E50,
    character: 0x59D0,
    is_final_mix: true,
};
/// The first one of America and Europe. Nobody knows yet how the one of Japan is.
pub(crate) const FIRST: Bbs = Bbs {
    version: 0x1C,
    length: 0x11B40,
    character: 0x59A8,
    is_final_mix: false,
};

/// How every save starts.
pub(crate) const MARK: &[u8] = b"BBSD";
const CHECK: usize = 0x0C;
const CHECKED_FROM: usize = 0x10;

const WORLD: usize = 0x14;
const CHARACTER: usize = 0x17;

// From the character.
const EXPERIENCE: usize = 0;
const MUNNY: usize = 4;
const MEDALS: usize = 8;
const LEVEL: usize = 0xC;
const ARENA_LEVEL: usize = 0x1C;
const DIFFICULTY: usize = 0x2DC;

const CHARACTERS: &Names = &[
    (1, "Ventus"),
    (2, "Aqua"),
    (3, "Terra"),
    (5, "Ventus"),
    (6, "Aqua"),
    (7, "Terra"),
];

const WORLDS: &Names = &[
    (0x1, "Land of Departure"),
    (0x2, "Dwarf Woodlands"),
    (0x3, "Castle of Dreams"),
    (0x4, "Enchanted Dominion"),
    (0x5, "The Mysterious Tower"),
    (0x6, "Radiant Garden"),
    (0x7, "Realm of Darkness"),
    (0x8, "Olympus Coliseum"),
    (0x9, "Deep Space"),
    (0xA, "Destiny Islands"),
    (0xB, "Neverland"),
    (0xC, "Disney Town"),
    (0xD, "Keyblade Graveyard"),
    (0xF, "Mirage Arena"),
    (0x10, "Command Board"),
    (0x11, "World Map"),
];

impl Game for Bbs {
    fn id(&self) -> &'static str {
        "kh-birth-by-sleep-final-mix"
    }

    fn length(&self) -> usize {
        self.length
    }

    /// The computer leaves more room after it.
    fn new_length(&self) -> usize {
        if self.is_final_mix {
            0x12000
        } else {
            self.length
        }
    }

    fn room(&self) -> Option<usize> {
        self.is_final_mix.then_some(0x13C00)
    }

    fn numbers(&self) -> Option<RangeInclusive<u16>> {
        self.is_final_mix.then_some(1..=99)
    }

    fn sections(&self) -> Vec<Section> {
        let at = |place: usize| [self.character + place];
        let general = vec![
            Field::long("munny", &at(MUNNY), 0..=999_999),
            Field::long("medals", &at(MEDALS), 0..=99_999),
            Field::two_bits("difficulty", self.character + DIFFICULTY, 6).one_of(&DIFFICULTIES),
        ];
        let character = vec![
            Field::short("level", &at(LEVEL), 1..=99),
            // It goes on after level 99.
            Field::long("experience", &at(EXPERIENCE), 0..=99_999_999),
            Field::short("arena-level", &at(ARENA_LEVEL), 1..=30),
        ];
        vec![
            Section::new("general", general),
            Section::new("character", character),
        ]
    }

    fn summary(&self, data: &[u8]) -> Summary {
        let name = |names, at: usize| data.get(at).and_then(|number| name_of(names, *number));
        Summary {
            level: number(data, self.character + LEVEL, 2),
            munny: u32_at(data, self.character + MUNNY),
            place: name(WORLDS, WORLD).map(str::to_owned),
            character: name(CHARACTERS, CHARACTER),
            ..Summary::default()
        }
    }

    fn seal(&self, data: &mut [u8]) -> Option<()> {
        let check = self.check(data)?;
        put(data, CHECK, &check.to_le_bytes())
    }
}

impl Bbs {
    pub(crate) fn is_version_of(&self, data: &[u8]) -> bool {
        u32_at(data, 4) == Some(self.version)
            && size_at(data, 8) == Some(self.length)
            && data.len() >= self.length
    }

    pub(crate) fn is_right(&self, data: &[u8]) -> bool {
        let check = self.check(data);
        check.is_some_and(|check| u32_at(data, CHECK) == Some(check))
    }

    /// The sum of all the numbers after it.
    fn check(&self, data: &[u8]) -> Option<u32> {
        let data = part(data, CHECKED_FROM, self.length - CHECKED_FROM)?;
        Some(numbers(data).fold(0, u32::wrapping_add))
    }
}
