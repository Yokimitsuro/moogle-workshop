//! Kingdom Hearts Re:Chain of Memories.

mod order;

pub(crate) use order::{from_playstation_3, to_playstation_3};

use std::ops::RangeInclusive;

use super::decks::{Decks, Letters};
use super::kh2::next;
use super::{Game, Summary};
use crate::bytes::{part, put, u32_at};
use crate::field::{Field, Section};

pub(crate) const LENGTH: usize = 0x3630;
/// How many bytes the check covers, after the header.
pub(crate) const CHECKED: usize = 0x3620;
/// What a save has first.
pub(crate) const VERSION: u32 = 7;
const HEADER: usize = 0x10;
const CHECK: usize = 4;

const CP: usize = 0x2D44;
const LEVEL: usize = 0x2D54;
const DECKS: Decks = Decks {
    first: 0x2904,
    next: 0x14,
};

pub(crate) struct ReCom;

impl Game for ReCom {
    fn id(&self) -> &'static str {
        "kh-re-chain-of-memories"
    }

    fn length(&self) -> usize {
        LENGTH
    }

    fn room(&self) -> Option<usize> {
        Some(0x3A30)
    }

    fn numbers(&self) -> Option<RangeInclusive<u16>> {
        Some(1..=99)
    }

    fn sections(&self) -> Vec<Section> {
        // The experience is not here: nobody knows the limit that the game has.
        let general = vec![Field::long("moogle-points", &[0x2D58], 0..=99_999).only(is_of_sora)];
        let character = vec![
            Field::long("level", &[LEVEL], 1..=99),
            Field::long("hp", &[0x2D3C, 0x2D38], 80..=560),
            Field::long("cp", &[CP], 275..=1625).only(is_of_sora),
            Field::long("attack-points", &[0x2D48], 10..=30).only(is_of_riku),
            // Two more in each level.
            Field::long("dark-points", &[0x2D4C], 8..=204).only(is_of_riku),
        ];
        vec![
            Section::new("general", general),
            Section::new("character", character),
        ]
    }

    fn summary(&self, data: &[u8]) -> Summary {
        Summary {
            level: u32_at(data, LEVEL),
            character: Some(if is_of_riku(data) { "Riku" } else { "Sora" }),
            ..Summary::default()
        }
    }

    fn seal(&self, data: &mut [u8]) -> Option<()> {
        let check = check(data)?;
        put(data, CHECK, &check.to_le_bytes())
    }

    fn use_letters_of(&self, data: &mut [u8], other: &[u8]) -> Option<()> {
        DECKS.write_as(data, letters(data)?, letters(other)?)
    }
}

/// The decks of Riku are already made, so he has no CP.
fn is_of_riku(data: &[u8]) -> bool {
    u32_at(data, CP) == Some(0)
}

fn is_of_sora(data: &[u8]) -> bool {
    !is_of_riku(data)
}

/// The ones of the region that a save is from.
fn letters(data: &[u8]) -> Option<Letters> {
    let mut names = DECKS.names(data)?.into_iter();
    Some(if names.any(|name| matches!(name[0], 0x81..=0x9F)) {
        Letters::Japanese
    } else {
        Letters::OneByte
    })
}

pub(crate) fn is_right(data: &[u8]) -> bool {
    check(data).is_some_and(|check| u32_at(data, CHECK) == Some(check))
}

/// Each byte only counts once, with its lowest bit at the top.
fn check(data: &[u8]) -> Option<u32> {
    let bytes = part(data, HEADER, CHECKED)?.iter();
    Some(!bytes.fold(u32::MAX, |crc, byte| next(crc ^ u32::from(*byte) << 31)))
}
