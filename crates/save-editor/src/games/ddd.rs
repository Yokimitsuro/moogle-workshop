//! Kingdom Hearts Dream Drop Distance.

use std::ops::RangeInclusive;

use super::{DIFFICULTIES, Game, Names, Summary, name_of};
use crate::bytes::{number, u32_at};
use crate::field::{Field, Section};

/// Where a version has its things.
pub(crate) struct Ddd {
    is_hd: bool,
    sora: usize,
    riku: usize,
    munny: usize,
}

pub(crate) const COMPUTER: Ddd = Ddd {
    is_hd: true,
    sora: 0xD1F0,
    riku: 0xD26C,
    munny: 0xD2EC,
};
pub(crate) const NINTENDO_3DS: Ddd = Ddd {
    is_hd: false,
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

impl Game for Ddd {
    fn id(&self) -> &'static str {
        "kh-dream-drop-distance-hd"
    }

    fn length(&self) -> usize {
        0x16600
    }

    fn room(&self) -> Option<usize> {
        Some(0x16600)
    }

    /// The first one is `CTR-P-AKH28-00`.
    fn numbers(&self) -> Option<RangeInclusive<u16>> {
        self.is_hd.then_some(0..=98)
    }

    fn shown(&self, number: u16) -> u16 {
        number + 1
    }

    fn sections(&self) -> Vec<Section> {
        let general = vec![
            Field::long("munny", &[self.munny], 0..=999_999),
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
            character("Sora", self.sora, &[self.sora, 0x28]),
            character("Riku", self.riku, &[self.riku]),
        ]
    }

    fn summary(&self, data: &[u8]) -> Summary {
        let world = data.get(WORLD).and_then(|world| name_of(WORLDS, *world));
        Summary {
            level: number(data, self.sora + LEVEL, 1),
            munny: u32_at(data, self.munny),
            seconds: None,
            place: world.map(str::to_owned),
            ..Summary::default()
        }
    }
}
