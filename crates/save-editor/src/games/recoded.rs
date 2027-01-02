//! Kingdom Hearts Re:coded.

use std::ops::{Range, RangeInclusive};

use super::ds::{RECODED, START};
use super::{Game, Summary, items};
use crate::bytes::u32_at;
use crate::field::{Field, Placed, Section};

const ITEMS: &str = include_str!("../../data/recoded-items.txt");

const TIME: usize = START + 0x28C8;
const EXPERIENCE: usize = START + 0x28CC;
const MUNNY: usize = START + 0x28D0;
const INVENTORY: usize = START + 0x28D8;
/// The chips that are in the Stat Matrix, from the first one of them.
const MATRIX: Placed = Placed {
    start: START + 0x2C6D,
    count: 200,
    size: 1,
};
const CHIPS: Range<usize> = 0x90..0xD0;
/// Each version of a Keyblade is an item, and the player has one of them.
const KEYBLADES: Range<usize> = 0xD0..0x10B;
/// What Sora wears: the Keyblade, the finish command and four accessories.
const WORN: Placed = Placed {
    start: START + 0x2DB4,
    count: 6,
    size: 2,
};

pub(crate) struct Recoded;

impl Game for Recoded {
    fn id(&self) -> &'static str {
        "kh-recoded"
    }

    fn length(&self) -> usize {
        RECODED.length
    }

    fn room(&self) -> Option<usize> {
        Some(RECODED.room)
    }

    fn numbers(&self) -> Option<RangeInclusive<u16>> {
        Some(1..=RECODED.slots)
    }

    fn seal(&self, data: &mut [u8]) -> Option<()> {
        RECODED.seal(data)
    }

    fn alone(&self, data: Vec<u8>) -> Option<Vec<u8>> {
        RECODED.cartridge(self.useful(&data))
    }

    fn sections(&self) -> Vec<Section> {
        let general = vec![
            Field::long("munny", &[MUNNY], 0..=999_999),
            Field::long("experience", &[EXPERIENCE], 0..=99_999_999),
        ];
        let item = |number: usize| {
            let (label, most) = match number {
                _ if KEYBLADES.contains(&number) => ("owned", 1),
                _ => ("count", items::MOST),
            };
            let field = Field::byte(label, &[INVENTORY + number], 0..=most);
            if CHIPS.contains(&number) {
                field.placed(MATRIX, number - CHIPS.start)
            } else {
                field.placed(WORN, number)
            }
        };
        let mut sections = vec![Section::new("general", general)];
        sections.extend(items::sections_with(ITEMS, item));
        sections
    }

    fn summary(&self, data: &[u8]) -> Summary {
        Summary {
            munny: u32_at(data, MUNNY),
            seconds: u32_at(data, TIME),
            ..Summary::default()
        }
    }
}
