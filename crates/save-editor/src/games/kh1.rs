//! Kingdom Hearts Final Mix.

use super::{Names, Summary, items, name_of};
use crate::bytes::{number, put, put_number, u32_at};
use crate::field::{Field, Section};

pub(crate) const LENGTH: usize = 0x16C00;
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
const DIFFICULTY: usize = 0x1642C;
const DIFFICULTIES: [(u32, &str); 3] = [(0, "beginner"), (1, "final-mix"), (2, "proud")];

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
    pub(super) const PLACE_LENGTH: usize = 0x20;
    pub(super) const DIFFICULTY: usize = 0x38;
    pub(super) const WORLD: usize = 0x3C;
    pub(super) const ROOM: usize = 0x3E;
    /// After it there is something that is the same in all of them.
    pub(super) const END: usize = 0x80;
}

pub(crate) fn sections() -> Vec<Section> {
    let general = vec![
        Field::long("munny", &[MUNNY], 0..=99_999),
        Field::long("difficulty", &[DIFFICULTY], 0..=2).one_of(&DIFFICULTIES),
    ];
    let magic = SPELLS.iter().zip(0..).map(|(name, bit)| {
        let at = FIRST_SPELL + usize::from(bit);
        Field::spell(at, bit, &LEARNED).named(name).of(name)
    });
    let mut sections = vec![Section::new("general", general)];
    sections.extend(CHARACTERS.iter().enumerate().map(character));
    sections.push(Section::new("magic", magic.collect()));
    sections.extend(items::sections(ITEMS, INVENTORY));
    sections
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

pub(crate) fn summary(data: &[u8], preview: Option<&[u8]>) -> Summary {
    let world = data.get(WORLD).and_then(|world| name_of(WORLDS, *world));
    let place = preview.and_then(place);
    Summary {
        level: number(data, FIRST_CHARACTER, 1),
        munny: u32_at(data, MUNNY),
        seconds: preview
            .and_then(|it| u32_at(it, preview::TIME))
            .map(|it| it / 60),
        place: place.or_else(|| world.map(str::to_owned)),
        character: None,
    }
}

/// Takes what the list says from the small file of another console.
pub(crate) fn copy_preview(preview: &mut [u8], other: &[u8]) {
    let list = preview::LEVEL..preview::END;
    if let (Some(to), Some(from)) = (preview.get_mut(list.clone()), other.get(list)) {
        to.copy_from_slice(from);
    }
}

/// The small file says the same as its slot again. Without `is_same_place`, its name of the place
/// is the one of another save.
pub(crate) fn update_preview(preview: &mut [u8], slot: &[u8], is_same_place: bool) -> Option<()> {
    let copies = [
        (FIRST_CHARACTER, 1, preview::LEVEL, 4),
        (MUNNY, 4, preview::MUNNY, 4),
        (DIFFICULTY, 4, preview::DIFFICULTY, 4),
        (WORLD, 2, preview::WORLD, 2),
        (ROOM, 2, preview::ROOM, 2),
    ];
    for (from, from_length, to, to_length) in copies {
        put_number(preview, to, to_length, number(slot, from, from_length)?)?;
    }
    if !is_same_place {
        let world = name_of(WORLDS, *slot.get(WORLD)?).unwrap_or_default();
        let mut text = encode(world);
        text.resize(preview::PLACE_LENGTH, 0);
        put(preview, preview::PLACE, &text)?;
        put_number(preview, preview::TIME, 4, 0)?;
    }
    Some(())
}

/// The name of the place in the language of the game. None when it has letters that are not known.
fn place(preview: &[u8]) -> Option<String> {
    let text = preview.get(preview::PLACE..preview::PLACE + preview::PLACE_LENGTH)?;
    let text = text.iter().take_while(|byte| **byte != 0);
    let text: Option<String> = text.map(|byte| decode(*byte)).collect();
    text.filter(|text| !text.is_empty())
}

/// This game does not use the letters of a computer.
fn decode(byte: u8) -> Option<char> {
    let letter = match byte {
        0x01 => b' ',
        0x21..=0x2A => byte - 0x21 + b'0',
        0x2B..=0x44 => byte - 0x2B + b'A',
        0x45..=0x5E => byte - 0x45 + b'a',
        0xED => return Some('í'),
        _ => return None,
    };
    Some(char::from(letter))
}

fn encode(text: &str) -> Vec<u8> {
    let letters = (1..=0x5E).filter_map(|byte| Some((decode(byte)?, byte)));
    let letters: Vec<_> = letters.collect();
    let find = |letter| letters.iter().find(|(other, _)| *other == letter);
    text.chars()
        .filter_map(|it| find(it).map(|(_, byte)| *byte))
        .collect()
}
