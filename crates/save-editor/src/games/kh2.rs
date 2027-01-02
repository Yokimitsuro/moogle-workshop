//! Kingdom Hearts II, with and without Final Mix. Each version keeps the same things in the same order,
//! with more or less room between them.

use std::ops::RangeInclusive;

use super::{DIFFICULTIES, Game, Names, Summary, at_clock, items, name_of};
use crate::bytes::{number, part, put, u32_at};
use crate::field::{Field, Section};

/// The letters of the region and the version. They come before the check.
const HEADER: usize = 8;

/// Where each version has its things. The next ones are measured from these places.
pub(crate) struct Kh2 {
    length: usize,
    header: [u8; HEADER],
    general: usize,
    sora: usize,
    forms: usize,
    /// How much there is from one form to the next one.
    form: usize,
    drive: usize,
    inventory: usize,
    is_final_mix: bool,
}

pub(crate) const FINAL_MIX: Kh2 = Kh2 {
    length: 0x10FC0,
    header: *b"KH2J\x3A\0\0\0",
    general: 0x2440,
    sora: 0x24F4,
    forms: 0x32F4,
    form: 0x38,
    drive: 0x3524,
    inventory: 0x3580,
    is_final_mix: true,
};
/// The first one of America and Europe.
pub(crate) const FIRST: Kh2 = Kh2 {
    length: 0xB4E0,
    header: *b"KH2U\x2D\0\0\0",
    general: 0x1600,
    sora: 0x1664,
    forms: 0x22C4,
    form: 0x28,
    drive: 0x242C,
    inventory: 0x2488,
    is_final_mix: false,
};
/// The first one of Japan, that came before.
pub(crate) const JAPAN: Kh2 = Kh2 {
    length: 0xB830,
    header: *b"KH2J\x2A\0\0\0",
    general: 0x1600,
    sora: 0x1664,
    forms: 0x2360,
    form: 0x28,
    drive: 0x24C8,
    inventory: 0x2524,
    is_final_mix: false,
};

const WORLD: usize = 0x0C;

// From the general part.
const MUNNY: usize = 0;
const TIME: usize = 4;
const DIFFICULTY: usize = 0x58;

// From the one of Sora.
/// The most that it can be, and then what it is now. Both get the same.
const HP: [usize; 2] = [1, 0];
const MP: [usize; 2] = [3, 2];
const AP_BOOSTS: usize = 4;
const STRENGTH_BOOSTS: usize = 5;
const MAGIC_BOOSTS: usize = 6;
const DEFENSE_BOOSTS: usize = 7;
const LEVEL: usize = 0xB;

// From the one of the drive gauge.
const SUMMON_LEVEL: usize = 2;
const DRIVE: [usize; 2] = [6, 5];

// From the inventory. The bits of what Sora has are after it.
const ITEMS: &str = include_str!("../../data/kh2-items.txt");
const SPELLS: [(&str, usize); 6] = [
    ("Fire", 0x14),
    ("Blizzard", 0x15),
    ("Thunder", 0x16),
    ("Cure", 0x17),
    ("Magnet", 0x4F),
    ("Reflect", 0x50),
];
const EXPERIENCE: usize = 0x160;

/// The name of each form, and the bit that says that Sora has it.
const FORMS: [(&str, usize, u8); 5] = [
    ("Valor Form", 0x140, 1),
    ("Wisdom Form", 0x140, 2),
    (LIMIT_FORM, 0x14A, 3),
    ("Master Form", 0x140, 6),
    ("Final Form", 0x140, 4),
];
/// Only Final Mix has it.
const LIMIT_FORM: &str = "Limit Form";

const SUMMONS: [(&str, usize, u8); 4] = [
    ("Chicken Little", 0x140, 3),
    ("Stitch", 0x140, 0),
    ("Genie", 0x144, 4),
    ("Peter Pan", 0x144, 5),
];

const WORLDS: &Names = &[
    (0x1, "Dark Margin"),
    (0x2, "Twilight Town"),
    (0x3, "Destiny Islands"),
    (0x4, "Hollow Bastion"),
    (0x5, "Beast's Castle"),
    (0x6, "Olympus Coliseum"),
    (0x7, "Agrabah"),
    (0x8, "The Land of Dragons"),
    (0x9, "100 Acre Wood"),
    (0xA, "Pride Lands"),
    (0xB, "Atlantica"),
    (0xC, "Disney Castle"),
    (0xD, "Timeless River"),
    (0xE, "Halloween Town"),
    (0xF, "World Map"),
    (0x10, "Port Royal"),
    (0x11, "Space Paranoids"),
    (0x12, "The World That Never Was"),
];

impl Game for Kh2 {
    fn id(&self) -> &'static str {
        "kh2-final-mix"
    }

    fn length(&self) -> usize {
        self.length
    }

    fn room(&self) -> Option<usize> {
        self.is_final_mix.then_some(self.length)
    }

    fn numbers(&self) -> Option<RangeInclusive<u16>> {
        self.is_final_mix.then_some(0..=98)
    }

    fn shown(&self, number: u16) -> u16 {
        number + 1
    }

    /// The game only loads the saves of its own region.
    fn header(&self) -> &[u8] {
        &self.header
    }

    fn sections(&self) -> Vec<Section> {
        let difficulties = if self.is_final_mix {
            &DIFFICULTIES[..]
        } else {
            &DIFFICULTIES[..3]
        };
        let most = difficulties.len() as u32 - 1;
        let difficulty = Field::byte("difficulty", &[self.general + DIFFICULTY], 0..=most);
        let general = vec![
            Field::long("munny", &[self.general + MUNNY], 0..=999_999),
            difficulty.one_of(difficulties),
        ];
        let mut sections = vec![
            Section::new("general", general),
            Section::new("character", self.sora()).named("Sora"),
            Section::new("magic", self.magic()),
            Section::new("forms", self.forms()),
            Section::new("summons", self.summons()),
        ];
        let has = |item| self.is_final_mix || !is_of_final_mix(item);
        sections.extend(items::sections(ITEMS, self.inventory, has));
        sections
    }

    fn summary(&self, data: &[u8]) -> Summary {
        let world = data.get(WORLD).and_then(|world| name_of(WORLDS, *world));
        let frames = self.frames(data);
        Summary {
            level: number(data, self.sora + LEVEL, 1),
            munny: u32_at(data, self.general + MUNNY),
            seconds: u32_at(data, self.general + TIME).map(|time| time / frames),
            place: world.map(str::to_owned),
            ..Summary::default()
        }
    }

    fn fit_clock(&self, data: &mut [u8], header: &[u8]) -> Option<()> {
        let clock = (self.frames(data), self.frames(header));
        let time = at_clock(u32_at(data, self.general + TIME)?, clock)?;
        put(data, self.general + TIME, &time.to_le_bytes())
    }

    fn seal(&self, data: &mut [u8]) -> Option<()> {
        let check = check(data)?;
        put(data, HEADER, &check.to_le_bytes())
    }
}

impl Kh2 {
    /// Whether a save is of this version. Each one has its own length.
    pub(crate) fn is_version_of(&self, data: &[u8]) -> bool {
        data.len() == self.length
    }

    fn sora(&self) -> Vec<Field> {
        let both = |places: [usize; 2], start: usize| places.map(|place| start + place);
        let at = |place: usize| [self.sora + place];
        let most_drive = if self.is_final_mix { 9 } else { 7 };
        vec![
            Field::byte("level", &at(LEVEL), 1..=99),
            Field::long("experience", &[self.inventory + EXPERIENCE], 0..=9_999_999),
            Field::byte("hp", &both(HP, self.sora), 20..=120),
            Field::byte("mp", &both(MP, self.sora), 100..=140),
            Field::byte("ap-boosts", &at(AP_BOOSTS), 0..=100),
            Field::byte("strength-boosts", &at(STRENGTH_BOOSTS), 0..=100),
            Field::byte("magic-boosts", &at(MAGIC_BOOSTS), 0..=100),
            Field::byte("defense-boosts", &at(DEFENSE_BOOSTS), 0..=100),
            Field::byte("drive", &both(DRIVE, self.drive), 3..=most_drive),
        ]
    }

    fn magic(&self) -> Vec<Field> {
        let spells = SPELLS.iter().map(|(name, at)| {
            let level = Field::byte("level", &[self.inventory + at], 0..=3);
            level.named(name).of(name)
        });
        spells.collect()
    }

    fn forms(&self) -> Vec<Field> {
        let forms = FORMS.iter();
        let forms = forms.filter(|(name, ..)| self.is_final_mix || *name != LIMIT_FORM);
        let forms = forms.enumerate().flat_map(|(index, form)| {
            let level = self.forms + index * self.form + 2;
            [
                self.owned(form),
                Field::byte("level", &[level], 1..=7).of(form.0),
            ]
        });
        forms.collect()
    }

    fn summons(&self) -> Vec<Field> {
        let level = Field::byte("level", &[self.drive + SUMMON_LEVEL], 1..=7).of("summons");
        let owned = SUMMONS.iter().map(|summon| self.owned(summon));
        owned.chain([level]).collect()
    }

    fn owned(&self, (name, at, bit): &(&'static str, usize, u8)) -> Field {
        Field::bit("owned", self.inventory + at, *bit)
            .named(name)
            .of(name)
    }

    /// How many the time counts in a second. The televisions of Europe had fewer.
    fn frames(&self, data: &[u8]) -> u32 {
        if !self.is_final_mix && data.starts_with(b"KH2E") {
            50
        } else {
            60
        }
    }
}

/// The items that the first versions do not have.
fn is_of_final_mix(item: usize) -> bool {
    matches!(
        item,
        0x32 | 0x37 | 0x39 | 0x3B | 0x52..=0x54 | 0xE1..=0xE3 | 0xEE..=0xF0 | 0x118..=0x137
    )
}

pub(crate) fn is_right(data: &[u8]) -> bool {
    check(data).is_some_and(|check| u32_at(data, HEADER) == Some(check))
}

/// A CRC-32 from the first bit, over everything except itself.
fn check(data: &[u8]) -> Option<u32> {
    const TABLE: [u32; 256] = table();
    let (start, rest) = (part(data, 0, HEADER)?, data.get(HEADER + 4..)?);
    Some(!start.iter().chain(rest).fold(u32::MAX, |crc, byte| {
        crc << 8 ^ TABLE[usize::from(crc.to_be_bytes()[0] ^ byte)]
    }))
}

/// The usual one has 8 steps for each number, but the game does 255.
const fn table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut index = 0;
    while index < 256 {
        #[expect(clippy::cast_possible_truncation, reason = "it is below 256")]
        let mut crc = (index as u32) << 24;
        let mut step = 0;
        while step < 255 {
            crc = next(crc);
            step += 1;
        }
        table[index] = crc;
        index += 1;
    }
    table
}

/// One step of the CRC of these games.
pub(super) const fn next(crc: u32) -> u32 {
    let change = if crc >> 31 == 1 { 0x04C1_1DB7 } else { 0 };
    crc << 1 ^ change
}
