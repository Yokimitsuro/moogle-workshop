//! Kingdom Hearts Re:Chain of Memories.

mod order;

pub(crate) use order::{from_playstation_3, to_playstation_3};

use super::Summary;
use super::kh2::next;
use crate::bytes::{part, put, u32_at};
use crate::field::{Field, Section};

pub(crate) const LENGTH: usize = 0x3630;
/// How many bytes the check covers, after the header.
pub(crate) const CHECKED: usize = 0x3620;
/// What a save has first.
pub(crate) const VERSION: u32 = 7;
const HEADER: usize = 0x10;
const CHECK: usize = 4;

const LEVEL: usize = 0x2D54;

pub(crate) fn sections() -> Vec<Section> {
    let general = vec![Field::long("moogle-points", &[0x2D58], 0..=99_999)];
    let character = vec![
        Field::long("level", &[LEVEL], 1..=99),
        Field::long("experience", &[0x2D50], 0..=9_999_999),
        Field::long("hp", &[0x2D3C, 0x2D38], 1..=9999),
        Field::long("cp", &[0x2D44], 1..=9999),
        Field::long("ap", &[0x2D48], 0..=999),
    ];
    vec![
        Section::new("general", general),
        Section::new("character", character),
    ]
}

pub(crate) fn summary(data: &[u8]) -> Summary {
    Summary {
        level: u32_at(data, LEVEL),
        ..Summary::default()
    }
}

pub(crate) fn is_right(data: &[u8]) -> bool {
    check(data).is_some_and(|check| u32_at(data, CHECK) == Some(check))
}

pub(crate) fn seal(data: &mut [u8]) -> Option<()> {
    let check = check(data)?;
    put(data, CHECK, &check.to_le_bytes())
}

/// Each byte only counts once, with its lowest bit at the top.
fn check(data: &[u8]) -> Option<u32> {
    let bytes = part(data, HEADER, CHECKED)?.iter();
    Some(!bytes.fold(u32::MAX, |crc, byte| next(crc ^ u32::from(*byte) << 31)))
}
