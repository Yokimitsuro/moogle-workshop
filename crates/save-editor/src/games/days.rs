//! Kingdom Hearts 358/2 Days. The one for PC keeps the same as the one of Nintendo DS.

use std::ops::RangeInclusive;

use super::ds::{DAYS, START};
use super::{DIFFICULTIES, Game, Summary, items};
use crate::bytes::u32_at;
use crate::field::{Field, Placed, Section};

const ITEMS: &str = include_str!("../../data/days-items.txt");

const TIME: usize = START;
const EXPERIENCE: usize = START + 4;
const MUNNY: usize = START + 8;
const HEARTS: usize = START + 0xC;
/// Small things one after the other, each one with the bits that it needs. They are in numbers of
/// four bytes, and the first one is in the highest bits.
const SMALL: usize = START + 0x10;
/// From here on, one bit for each item that the player has ever had.
const KNOWN: usize = 0x4DB;
const INVENTORY: usize = START + 0x810;
/// The panels that are set: three pages of forty places.
const PANELS: Placed = Placed {
    start: START + 0xEE0,
    count: 120,
    size: 2,
};

const MOST_POINTS: u32 = 999_999;
/// Each one opens a place for a panel. Fifteen are open from the start, and there are 120.
const SLOT_RELEASER: usize = 1;
const MOST_RELEASERS: u32 = 105;

/// The byte and the bit of one of the small things.
const fn small(index: usize) -> (usize, u8) {
    let bit = 31 - index % 32;
    (SMALL + index / 32 * 4 + bit / 8, (bit % 8) as u8)
}

pub(crate) struct Days;

impl Game for Days {
    fn id(&self) -> &'static str {
        "kh-358-2-days"
    }

    fn length(&self) -> usize {
        DAYS.length
    }

    fn room(&self) -> Option<usize> {
        Some(DAYS.room)
    }

    fn numbers(&self) -> Option<RangeInclusive<u16>> {
        Some(1..=DAYS.slots)
    }

    fn seal(&self, data: &mut [u8]) -> Option<()> {
        DAYS.seal(data)
    }

    fn alone(&self, data: Vec<u8>) -> Option<Vec<u8>> {
        DAYS.cartridge(self.useful(&data))
    }

    fn sections(&self) -> Vec<Section> {
        let (place, last) = small(0x40B);
        let general = vec![
            Field::long("munny", &[MUNNY], 0..=MOST_POINTS),
            Field::long("heart-points", &[HEARTS], 0..=MOST_POINTS),
            Field::long("experience", &[EXPERIENCE], 0..=MOST_POINTS),
            Field::two_bits("difficulty", place, last).one_of(&DIFFICULTIES[..3]),
        ];
        let item = |number: usize| {
            let most = match number {
                SLOT_RELEASER => MOST_RELEASERS,
                _ => items::MOST,
            };
            let (place, bit) = small(KNOWN + number);
            Field::byte("count", &[INVENTORY + number], 0..=most)
                .known(place, bit)
                .placed(PANELS, number)
        };
        let mut sections = vec![Section::new("general", general)];
        sections.extend(items::sections_with(ITEMS, item));
        sections
    }

    fn summary(&self, data: &[u8]) -> Summary {
        Summary {
            munny: u32_at(data, MUNNY),
            seconds: u32_at(data, TIME),
            day: u32_at(data, SMALL).map(|first| first >> 23),
            ..Summary::default()
        }
    }
}
