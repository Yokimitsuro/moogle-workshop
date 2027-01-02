//! Kingdom Hearts, with and without Final Mix. Both keep their things in the same places, except the
//! difficulty.

use std::ops::RangeInclusive;

use super::letters::Letters;
use super::{Game, Names, Summary, items, name_of};
use crate::bytes::{number, part, put, put_number, u32_at};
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

/// The small file next to each slot, with what the list of the game says about it.
pub(crate) const PREVIEW_LENGTH: usize = 0x400;

const ITEMS: &str = include_str!("../../data/kh1-items.txt");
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

/// Where the small file has the same things.
mod preview {
    pub(super) const LEVEL: usize = 0x08;
    pub(super) const MUNNY: usize = 0x0C;
    pub(super) const TIME: usize = 0x10;
    pub(super) const PLACE: usize = 0x14;
    pub(super) const PLACE_LENGTH: usize = 0x24;
    pub(super) const DIFFICULTY: usize = 0x38;
    pub(super) const WORLD: usize = 0x3C;
    pub(super) const ROOM: usize = 0x3E;
}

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
        sections.extend(CHARACTERS.iter().enumerate().map(character));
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

impl Kh1 {
    /// The small file says what its slot has now. The time and the place are only in it.
    pub(crate) fn update_preview(&self, preview: &mut [u8], slot: &[u8]) -> Option<()> {
        let copies = [
            (FIRST_CHARACTER, 1, preview::LEVEL, 4),
            (MUNNY, 4, preview::MUNNY, 4),
            (self.difficulty, 4, preview::DIFFICULTY, 4),
            (WORLD, 2, preview::WORLD, 2),
        ];
        for (from, from_length, to, to_length) in copies {
            put_number(preview, to, to_length, number(slot, from, from_length)?)?;
        }
        // PlayStation 2 leaves the room at zero.
        if Letters::of(place(preview)?) == Letters::Own {
            put_number(preview, preview::ROOM, 2, number(slot, ROOM, 2)?)?;
        }
        Some(())
    }

    /// The same for a slot that comes from another place. `other` is its small file there, if it has
    /// one. Without the name of the place, the list says the world.
    pub(crate) fn take_preview(
        &self,
        preview: &mut [u8],
        slot: &[u8],
        other: Option<&[u8]>,
    ) -> Option<()> {
        let time = other.and_then(|it| u32_at(it, preview::TIME));
        let letters = Letters::of(place(preview)?);
        let fits = |name: &Vec<u8>| (1..preview::PLACE_LENGTH).contains(&name.len());
        let world = || letters.write(name_of(WORLDS, *slot.get(WORLD)?)?);
        let name = other.and_then(|it| letters.take(place(it)?));
        let mut name = name.filter(fits).or_else(world).unwrap_or_default();
        name.resize(preview::PLACE_LENGTH, 0);
        put(preview, preview::PLACE, &name)?;
        put_number(preview, preview::TIME, 4, time.unwrap_or_default())?;
        self.update_preview(preview, slot)
    }
}

/// What the small file knows better than its slot. `frames` is how many there are in a second.
pub(crate) fn read_preview(summary: &mut Summary, preview: &[u8], frames: u32) {
    summary.seconds = u32_at(preview, preview::TIME).map(|time| time / frames);
    let place = place(preview).and_then(|name| Letters::of(name).read(name));
    if let Some(place) = place.filter(|name| !name.is_empty()) {
        summary.place = Some(place);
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

fn character((index, name): (usize, &&'static str)) -> Section {
    let start = FIRST_CHARACTER + index * NEXT_CHARACTER;
    let at = |place: usize| start + place;
    let fields = vec![
        Field::byte("level", &[at(0), at(0x34)], 1..=100),
        Field::long("experience", &[at(0x3C)], 0..=9_999_999),
        // The life of now and the most that it can be.
        Field::byte("hp", &[at(2), at(1)], 1..=255),
        Field::byte("mp", &[at(4), at(3)], 0..=99),
        Field::byte("ap", &[at(5)], 0..=99),
        Field::byte("strength", &[at(6)], 0..=99),
        Field::byte("defense", &[at(7)], 0..=99),
    ];
    let fields = fields.into_iter().map(|field| field.of(index)).collect();
    Section::new("character", fields).named(name)
}

/// The name of the place, in the language and with the letters of the game.
fn place(preview: &[u8]) -> Option<&[u8]> {
    let text = part(preview, preview::PLACE, preview::PLACE_LENGTH)?;
    text.split(|byte| *byte == 0).next()
}
