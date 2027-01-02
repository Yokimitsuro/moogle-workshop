//! Kingdom Hearts Dream Drop Distance.

use super::{DIFFICULTIES, Names, Summary, name_of};
use crate::bytes::{number, u32_at};
use crate::field::{Field, Section};

/// Where a version has its things.
pub(crate) struct Places {
    sora: usize,
    riku: usize,
    munny: usize,
}

pub(crate) const COMPUTER: Places = Places {
    sora: 0xD1F0,
    riku: 0xD26C,
    munny: 0xD2EC,
};
pub(crate) const NINTENDO_3DS: Places = Places {
    sora: 0xD1CC,
    riku: 0xD248,
    munny: 0xD2C8,
};

/// From the experience of a character.
const DROP_POINTS: usize = 0x14;
const LEVEL: usize = 0x24;
const WORLD: usize = 0x94;

const WORLDS: &Names = &[
    (0x1, "Destiny Islands"),
    (0x2, "The Mysterious Tower"),
    (0x3, "Traverse Town"),
    (0x4, "Country of the Musketeers"),
    (0x5, "Symphony of Sorcery"),
    (0x6, "Prankster's Paradise"),
    (0x7, "Radiant Garden"),
    (0x8, "La Cité des Cloches"),
    (0x9, "The Grid"),
    (0xA, "The World That Never Was"),
    (0xB, "World Map"),
    (0xE, "Traverse Town"),
];

pub(crate) fn sections(places: &Places) -> Vec<Section> {
    let general = vec![
        Field::long("munny", &[places.munny], 0..=999_999),
        // The second one is for the list of the game.
        Field::byte("difficulty", &[0x92, 0x20], 0..=3).one_of(&DIFFICULTIES),
    ];
    let character = |name, start: usize, experience: &[usize]| {
        let fields = vec![
            Field::byte("level", &[start + LEVEL], 1..=99),
            Field::long("experience", experience, 0..=9_999_999),
            Field::short("drop-points", &[start + DROP_POINTS], 0..=9999),
        ];
        let fields = fields.into_iter().map(|field| field.of(name)).collect();
        Section::new("character", fields).named(name)
    };
    vec![
        Section::new("general", general),
        character("Sora", places.sora, &[places.sora, 0x28]),
        character("Riku", places.riku, &[places.riku]),
    ]
}

pub(crate) fn summary(data: &[u8], places: &Places) -> Summary {
    let world = data.get(WORLD).and_then(|world| name_of(WORLDS, *world));
    Summary {
        level: number(data, places.sora + LEVEL, 1),
        munny: u32_at(data, places.munny),
        seconds: None,
        place: world.map(str::to_owned),
        ..Summary::default()
    }
}
