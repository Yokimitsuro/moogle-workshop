//! Kingdom Hearts Chain of Memories, of Game Boy Advance. Sora and Riku have saves of their own, with
//! what the list of the game says of each one after it.

use super::decks::{Decks, Letters};
use super::{Game, Names, Summary, name_of};
use crate::bytes::{part, put, u16_at, u32_at};
use crate::field::{Field, Section};

/// The saves of one of the two.
#[derive(Debug)]
pub(crate) struct Com {
    character: &'static str,
    /// Without what the list says.
    pub(crate) save: usize,
}

pub(crate) const SORA: Com = Com {
    character: "Sora",
    save: 0xF14,
};
pub(crate) const RIKU: Com = Com {
    character: "Riku",
    save: 0x418,
};

/// How long is what the list says of a save.
pub(crate) const ENTRY: usize = 8;
/// A place with a save starts with this letter.
const MARK: &[u8] = b"K";
const HEADER: &[u8] = b"KHCOM_BACKUP_VER00000012";
/// The end of the header in Europe.
const EUROPE: &[u8] = b"13";
const CHECK: usize = 0x18;

const HP: usize = 0x20;
const CP: usize = 0x22;
const DARK_POINTS: usize = 0x24;
const ATTACK_POINTS: usize = 0x26;
const EXPERIENCE: usize = 0x28;
const LEVEL: usize = 0x30;
const MOOGLE_POINTS: usize = 0x9C;
const HP_NOW: usize = 0xAA;
const TIME: usize = 0xB0;
const WORLD: usize = 0xBC;
/// Only Sora has them.
const DECKS: Decks = Decks {
    first: 0xCAE,
    next: 0xE0,
};
/// From what the list says.
const LEVEL_IN_LIST: usize = 2;

const WORLDS: &Names = &[
    (0x1, "Agrabah"),
    (0x2, "Atlantica"),
    (0x3, "Olympus Coliseum"),
    (0x4, "Wonderland"),
    (0x5, "Monstro"),
    (0x6, "Halloween Town"),
    (0x7, "Neverland"),
    (0x8, "Hollow Bastion"),
    (0x9, "Destiny Islands"),
    (0xA, "Traverse Town"),
    (0xB, "Twilight Town"),
    (0xC, "Castle Oblivion"),
    (0xD, "100 Acre Wood"),
];

impl Game for Com {
    fn id(&self) -> &'static str {
        "kh-chain-of-memories"
    }

    fn length(&self) -> usize {
        self.save + ENTRY
    }

    fn sections(&self) -> Vec<Section> {
        let mut character = vec![
            Field::byte("level", &[LEVEL, self.save + LEVEL_IN_LIST], 1..=99),
            Field::long("experience", &[EXPERIENCE], 0..=999_999),
            Field::short("hp", &[HP, HP_NOW], 80..=560),
        ];
        if self.save == RIKU.save {
            character.extend([
                Field::short("attack-points", &[ATTACK_POINTS], 10..=30),
                // Two more in each level.
                Field::short("dark-points", &[DARK_POINTS], 8..=204),
            ]);
            return vec![Section::new("character", character)];
        }
        character.push(Field::short("cp", &[CP], 275..=1900));
        let general = vec![Field::long("moogle-points", &[MOOGLE_POINTS], 0..=99_999)];
        vec![
            Section::new("general", general),
            Section::new("character", character),
        ]
    }

    fn summary(&self, data: &[u8]) -> Summary {
        let world = data.get(WORLD).and_then(|world| name_of(WORLDS, *world));
        Summary {
            level: data.get(LEVEL).copied().map(u32::from),
            seconds: u32_at(data, TIME),
            place: world.map(str::to_owned),
            character: Some(self.character),
            ..Summary::default()
        }
    }

    fn seal(&self, data: &mut [u8]) -> Option<()> {
        let check = check(data.get(..self.save)?, CHECK);
        put(data, CHECK, &check.to_le_bytes())
    }

    fn header(&self) -> &[u8] {
        HEADER
    }

    fn use_letters_of(&self, data: &mut [u8], other: &[u8]) -> Option<()> {
        if self.save == RIKU.save {
            return Some(());
        }
        DECKS.write_as(data, letters(data)?, letters(other)?)
    }
}

/// The ones of the region that a save is from.
fn letters(data: &[u8]) -> Option<Letters> {
    if part(data, HEADER.len() - EUROPE.len(), EUROPE.len())? == EUROPE {
        return Some(Letters::OneByte);
    }
    let has_zeros = DECKS.names(data)?.iter().all(|name| name[1] == 0);
    Some(if has_zeros {
        Letters::TwoBytes
    } else {
        Letters::Japanese
    })
}

impl Com {
    /// A place that the player has not used has something else.
    pub(crate) fn is_used(&self, data: &[u8]) -> bool {
        data.starts_with(MARK)
    }

    pub(crate) fn is_version_of(&self, data: &[u8]) -> bool {
        data.len() == self.length() && self.is_used(data)
    }

    pub(crate) fn is_right(&self, data: &[u8]) -> bool {
        let save = data.get(..self.save);
        save.is_some_and(|save| u16_at(save, CHECK) == Some(check(save, CHECK)))
    }
}

/// The sum of all the numbers of a part, as if the check itself was zero. What goes over the highest
/// number starts again from zero.
pub(crate) fn check(data: &[u8], at: usize) -> u16 {
    let (numbers, _) = data.as_chunks();
    let sum: u32 = numbers
        .iter()
        .map(|it| u32::from(u16::from_le_bytes(*it)))
        .sum();
    let own = u16_at(data, at).unwrap_or_default();
    let rest = (sum - u32::from(own)) % u32::from(u16::MAX);
    !u16::try_from(rest).unwrap_or_default()
}
