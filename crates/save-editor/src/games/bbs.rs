//! Kingdom Hearts Birth by Sleep Final Mix.

use super::{Names, Summary, name_of};
use crate::bytes::{number, numbers, part, put, size_at, u32_at};
use crate::field::{Field, Section};

/// The computer leaves more room after it.
pub(crate) const LENGTH: usize = 0x11E50;
const FINAL_MIX: u32 = 0x1D;
const CHECK: usize = 0x0C;
const CHECKED_FROM: usize = 0x10;

const WORLD: usize = 0x14;
const CHARACTER: usize = 0x17;
const EXPERIENCE: usize = 0x59D0;
const MUNNY: usize = 0x59D4;
const MEDALS: usize = 0x59D8;
const LEVEL: usize = 0x59DC;

const DIFFICULTIES: [(u32, &str); 4] = [
    (0x08, "beginner"),
    (0x48, "standard"),
    (0x88, "proud"),
    (0xC8, "critical"),
];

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

pub(crate) fn sections() -> Vec<Section> {
    let general = vec![
        Field::long("munny", &[MUNNY], 0..=999_999),
        Field::long("medals", &[MEDALS], 0..=99_999),
        Field::byte("difficulty", &[0x5CAC], 0..=255).one_of(&DIFFICULTIES),
    ];
    let character = vec![
        Field::short("level", &[LEVEL], 1..=99),
        // It goes on after level 99.
        Field::long("experience", &[EXPERIENCE], 0..=99_999_999),
        Field::short("arena-level", &[0x59EC], 1..=99),
    ];
    vec![
        Section::new("general", general),
        Section::new("character", character),
    ]
}

pub(crate) fn summary(data: &[u8]) -> Summary {
    let name = |names, at: usize| data.get(at).and_then(|number| name_of(names, *number));
    Summary {
        level: number(data, LEVEL, 2),
        munny: u32_at(data, MUNNY),
        seconds: None,
        place: name(WORLDS, WORLD).map(str::to_owned),
        character: name(CHARACTERS, CHARACTER),
    }
}

/// The other versions keep their things in other places.
pub(crate) fn is_final_mix(data: &[u8]) -> bool {
    u32_at(data, 4) == Some(FINAL_MIX) && size_at(data, 8) == Some(LENGTH) && data.len() >= LENGTH
}

pub(crate) fn is_right(data: &[u8]) -> bool {
    check(data).is_some_and(|check| u32_at(data, CHECK) == Some(check))
}

pub(crate) fn seal(data: &mut [u8]) -> Option<()> {
    let check = check(data)?;
    put(data, CHECK, &check.to_le_bytes())
}

/// The sum of all the numbers after it.
fn check(data: &[u8]) -> Option<u32> {
    let data = part(data, CHECKED_FROM, LENGTH - CHECKED_FROM)?;
    Some(numbers(data).fold(0, u32::wrapping_add))
}
