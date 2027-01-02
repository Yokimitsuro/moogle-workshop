//! Kingdom Hearts, with and without Final Mix. Both keep their things in the same places, except the
//! difficulty.

mod letters;
mod preview;

pub(crate) use preview::PREVIEW_LENGTH;

use std::ops::RangeInclusive;

use super::{Game, Names, Summary, items, name_of};
use crate::bytes::{number, u32_at};
use crate::field::{Field, Section};

pub(crate) const LENGTH: usize = 0x16C00;

/// How each version is.
pub(crate) struct Kh1 {
    /// What a save has first.
    pub(crate) version: u32,
    difficulty: usize,
    difficulties: &'static [(u32, &'static str)],
    is_final_mix: bool,
}

pub(crate) const FINAL_MIX: Kh1 = Kh1 {
    version: 5,
    difficulty: 0x1642C,
    difficulties: &[(0, "beginner"), (1, "final-mix"), (2, "proud")],
    is_final_mix: true,
};
/// The first one of Japan does not have difficulties.
pub(crate) const FIRST: Kh1 = Kh1 {
    version: 4,
    difficulty: 0x16418,
    difficulties: &[(0, "normal"), (1, "expert")],
    is_final_mix: false,
};

const ITEMS: &str = include_str!("../../../data/kh1-items.txt");
const INVENTORY: usize = 0x499;
const FIRST_CHARACTER: usize = 0x04;
const NEXT_CHARACTER: usize = 0x74;
const CHARACTERS: [&str; 10] = [
    "Sora",
    "Donald",
    "Goofy",
    "Tarzan",
    "Winnie the Pooh",
    "Aladdin",
    "Ariel",
    "Jack Skellington",
    "Peter Pan",
    "Beast",
];

const SPELLS: [&str; 7] = [
    "Fire", "Blizzard", "Thunder", "Cure", "Gravity", "Stop", "Aero",
];
const FIRST_SPELL: usize = 0x492;
/// Sora and Donald learn the spells at the same time.
const LEARNED: [usize; 2] = [0x74, 0xE8];

const WORLD: usize = 0x2040;
const ROOM: usize = 0x2044;
const MUNNY: usize = 0x1641C;

const WORLDS: &Names = &[
    (0x0, "Dive to the Heart"),
    (0x1, "Destiny Islands"),
    (0x2, "Disney Castle"),
    (0x3, "Traverse Town"),
    (0x4, "Wonderland"),
    (0x5, "Deep Jungle"),
    (0x6, "100 Acre Wood"),
    (0x8, "Agrabah"),
    (0x9, "Atlantica"),
    (0xA, "Halloween Town"),
    (0xB, "Olympus Coliseum"),
    (0xC, "Monstro"),
    (0xD, "Neverland"),
    (0xF, "Hollow Bastion"),
    (0x10, "End of the World"),
];

impl Game for Kh1 {
    fn id(&self) -> &'static str {
        "kh1-final-mix"
    }

    fn length(&self) -> usize {
        LENGTH
    }

    fn room(&self) -> Option<usize> {
        self.is_final_mix.then_some(0x16C40)
    }

    fn numbers(&self) -> Option<RangeInclusive<u16>> {
        self.is_final_mix.then_some(1..=99)
    }

    fn sections(&self) -> Vec<Section> {
        let most = self.difficulties.len() as u32 - 1;
        let difficulty = Field::long("difficulty", &[self.difficulty], 0..=most);
        let general = vec![
            Field::long("munny", &[MUNNY], 0..=99_999),
            difficulty.one_of(self.difficulties),
        ];
        let magic = SPELLS.iter().zip(0..).map(|(name, bit)| {
            let at = FIRST_SPELL + usize::from(bit);
            Field::spell(at, bit, &LEARNED).named(name).of(name)
        });
        let has = |item| self.is_final_mix || !is_of_final_mix(item);
        let mut sections = vec![Section::new("general", general)];
        let characters = CHARACTERS.iter().enumerate();
        sections.extend(characters.map(|(index, name)| self.character(index, name)));
        sections.push(Section::new("magic", magic.collect()));
        sections.extend(items::sections(ITEMS, INVENTORY, has));
        sections
    }

    fn summary(&self, data: &[u8]) -> Summary {
        let world = data.get(WORLD).and_then(|world| name_of(WORLDS, *world));
        Summary {
            level: number(data, FIRST_CHARACTER, 1),
            munny: u32_at(data, MUNNY),
            place: world.map(str::to_owned),
            ..Summary::default()
        }
    }
}

/// The items that the first version does not have.
fn is_of_final_mix(item: usize) -> bool {
    matches!(
        item,
        0x09..=0x10
            | 0x38
            | 0x3A..=0x47
            | 0x65
            | 0x66
            | 0x74
            | 0x75
            | 0x84
            | 0x85
            | 0x95..=0x97
            | 0x9B..=0x9D
    )
}

impl Kh1 {
    fn character(&self, index: usize, name: &'static str) -> Section {
        let start = FIRST_CHARACTER + index * NEXT_CHARACTER;
        let at = |place: usize| start + place;
        // At level 100: Beast in Final Mix, and Sora with the shield in the first version.
        let most_hp = if self.is_final_mix { 90 } else { 111 };
        let fields = vec![
            Field::byte("level", &[at(0), at(0x34)], 1..=100),
            Field::long("experience", &[at(0x3C)], 0..=999_999),
            // The life of now and the most that it can be.
            Field::byte("hp", &[at(2), at(1)], 1..=most_hp),
            Field::byte("mp", &[at(4), at(3)], 0..=10),
            Field::byte("ap", &[at(5)], 0..=100),
            Field::byte("strength", &[at(6)], 0..=100),
            Field::byte("defense", &[at(7)], 0..=100),
        ];
        let fields = fields.into_iter().map(|field| field.of(index)).collect();
        Section::new("character", fields).named(name)
    }
}
