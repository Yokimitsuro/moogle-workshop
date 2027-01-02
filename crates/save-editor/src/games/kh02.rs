//! Kingdom Hearts 0.2 Birth by Sleep: A Fragmentary Passage.

use std::ops::RangeInclusive;

use super::{DIFFICULTIES, Game, Names, Summary, name_of, unreal_date};
use crate::bytes::{number, part, put};
use crate::field::{Field, Section};

pub(crate) const LENGTH: usize = 0x3B40;

/// How a save starts when it is not the one of the game itself.
const HEADER: [u8; 1] = [5];

const DIFFICULTY: usize = 0x04;
const TIME: usize = 0x10;
const EXPERIENCE: usize = 0x18;
const LEVEL: usize = 0x20;
const LOCATION: usize = 0x24;
const DATE: usize = 0x28;

/// How many the player has, and then what the menu knows of it.
const ITEMS: usize = 0xB04;
const ITEM: usize = 8;
const FOUND: u8 = 3;
const ITEM_NAMES: [&str; 7] = [
    "Potion",
    "Hi-Potion",
    "Mega-Potion",
    "Ether",
    "Mega-Ether",
    "Elixir",
    "Megalixir",
];

/// The first number of each place, because most of them have several.
const LOCATIONS: &Names = &[
    (0x19, "Destiny Islands"),
    (0x17, "Depths of Darkness"),
    (0x16, "Path's End"),
    (0x14, "Rocky Path"),
    (0x13, "Uncertain Path"),
    (0x04, "The World Within"),
    (0x01, "Castle Town"),
    (0x00, "Main Road"),
];

pub(crate) fn is_used(data: &[u8]) -> bool {
    data.len() == LENGTH && data[0] & 1 == 1 && data[DIFFICULTY] <= 3
}

pub(crate) struct Kh02;

impl Game for Kh02 {
    fn id(&self) -> &'static str {
        "kh-0.2-birth-by-sleep"
    }

    fn length(&self) -> usize {
        LENGTH
    }

    fn room(&self) -> Option<usize> {
        Some(LENGTH)
    }

    fn numbers(&self) -> Option<RangeInclusive<u16>> {
        Some(1..=99)
    }

    fn date(&self, data: &[u8]) -> Option<i64> {
        unreal_date(data, DATE)
    }

    fn header(&self) -> &[u8] {
        &HEADER
    }

    fn sections(&self) -> Vec<Section> {
        let general = vec![Field::byte("difficulty", &[DIFFICULTY], 0..=3).one_of(&DIFFICULTIES)];
        let character = vec![
            // Aqua starts at level 50.
            Field::byte("level", &[LEVEL], 50..=99),
            Field::long("experience", &[EXPERIENCE], 0..=9_999_999),
        ];
        let items = ITEM_NAMES.iter().enumerate().map(|(index, name)| {
            let count = Field::byte("count", &[ITEMS + index * ITEM], 0..=99);
            count.named(name).of(name)
        });
        vec![
            Section::new("general", general),
            Section::new("character", character),
            Section::new("recovery", items.collect()),
        ]
    }

    fn summary(&self, data: &[u8]) -> Summary {
        let location = data.get(LOCATION).copied();
        let location = location.and_then(|location| {
            let mut first = LOCATIONS.iter().map(|(number, _)| *number);
            name_of(LOCATIONS, first.find(|first| *first <= location)?)
        });
        Summary {
            level: number(data, LEVEL, 1),
            munny: None,
            seconds: seconds(data),
            place: location.map(str::to_owned),
            ..Summary::default()
        }
    }

    /// The menu only shows what the player has found.
    fn seal(&self, data: &mut [u8]) -> Option<()> {
        for index in 0..ITEM_NAMES.len() {
            let at = ITEMS + index * ITEM;
            if number(data, at, 2)? > 0 && data[at + 4] == 0 {
                put(data, at + 4, &[FOUND])?;
            }
        }
        Some(())
    }
}

/// It is the only game that keeps the time with decimals.
fn seconds(data: &[u8]) -> Option<u32> {
    let time = f32::from_le_bytes(part(data, TIME, 4)?.try_into().ok()?);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the decimals are not needed, and it cannot be negative"
    )]
    let seconds = (time >= 0.0).then_some(time as u32);
    seconds
}
