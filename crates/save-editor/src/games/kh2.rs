//! Kingdom Hearts II Final Mix.

use super::{DIFFICULTIES, Names, Summary, items, name_of};
use crate::bytes::{number, part, put, u32_at};
use crate::field::{Field, Section};

pub(crate) const LENGTH: usize = 0x10FC0;
/// The first version of the game, that is not Final Mix.
pub(crate) const FIRST_LENGTH: usize = 0xB4E0;
/// The letters of the region and the version. They come before the check.
pub(crate) const HEADER: usize = 8;
pub(crate) const COMPUTER_HEADER: [u8; HEADER] = *b"KH2J\x3A\0\0\0";

const ITEMS: &str = include_str!("../../data/kh2-items.txt");
const INVENTORY: usize = 0x3580;
const WORLD: usize = 0x0C;
const MUNNY: usize = 0x2440;
const TIME: usize = 0x2444;
const LEVEL: usize = 0x24FF;

const SPELLS: [(&str, usize); 6] = [
    ("Fire", 0x3594),
    ("Blizzard", 0x3595),
    ("Thunder", 0x3596),
    ("Cure", 0x3597),
    ("Magnet", 0x35CF),
    ("Reflect", 0x35D0),
];

/// The name of each form, and the bit that says that Sora has it.
const FORMS: [(&str, usize, u8); 5] = [
    ("Valor Form", 0x36C0, 1),
    ("Wisdom Form", 0x36C0, 2),
    ("Limit Form", 0x36CA, 3),
    ("Master Form", 0x36C0, 6),
    ("Final Form", 0x36C0, 4),
];
const FIRST_FORM: usize = 0x32F4;
const NEXT_FORM: usize = 0x38;

const SUMMONS: [(&str, usize, u8); 4] = [
    ("Chicken Little", 0x36C0, 3),
    ("Stitch", 0x36C0, 0),
    ("Genie", 0x36C4, 4),
    ("Peter Pan", 0x36C4, 5),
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

pub(crate) fn sections() -> Vec<Section> {
    let general = vec![
        Field::long("munny", &[MUNNY], 0..=999_999),
        Field::byte("difficulty", &[0x2498], 0..=3).one_of(&DIFFICULTIES),
    ];
    let sora = vec![
        Field::byte("level", &[LEVEL], 1..=99),
        Field::long("experience", &[0x36E0], 0..=9_999_999),
        Field::byte("hp", &[0x24F5, 0x24F4], 1..=255),
        Field::byte("mp", &[0x24F7, 0x24F6], 0..=255),
        Field::byte("ap-boosts", &[0x24F8], 0..=100),
        Field::byte("strength-boosts", &[0x24F9], 0..=100),
        Field::byte("magic-boosts", &[0x24FA], 0..=100),
        Field::byte("defense-boosts", &[0x24FB], 0..=100),
        Field::byte("drive", &[0x352A, 0x3529], 0..=9),
    ];
    let magic = SPELLS.map(|(name, at)| Field::byte("level", &[at], 0..=3).named(name).of(name));
    let forms = FORMS.into_iter().enumerate();
    let forms = forms.flat_map(|(index, (name, at, bit))| {
        let level = FIRST_FORM + index * NEXT_FORM + 2;
        [
            Field::bit("owned", at, bit).named(name).of(name),
            Field::byte("level", &[level], 1..=7).of(name),
        ]
    });
    let owned = |(name, at, bit)| Field::bit("owned", at, bit).named(name).of(name);
    let mut summons = SUMMONS.map(owned).to_vec();
    summons.push(Field::byte("level", &[0x3526], 1..=7).of("summons"));
    let mut sections = vec![
        Section::new("general", general),
        Section::new("character", sora).named("Sora"),
        Section::new("magic", magic.to_vec()),
        Section::new("forms", forms.collect()),
        Section::new("summons", summons),
    ];
    sections.extend(items::sections(ITEMS, INVENTORY));
    sections
}

pub(crate) fn summary(data: &[u8]) -> Summary {
    let world = data.get(WORLD).and_then(|world| name_of(WORLDS, *world));
    Summary {
        level: number(data, LEVEL, 1),
        munny: u32_at(data, MUNNY),
        seconds: u32_at(data, TIME).map(|time| time / 60),
        place: world.map(str::to_owned),
        ..Summary::default()
    }
}

pub(crate) fn is_right(data: &[u8]) -> bool {
    check(data).is_some_and(|check| u32_at(data, HEADER) == Some(check))
}

pub(crate) fn seal(data: &mut [u8]) -> Option<()> {
    let check = check(data)?;
    put(data, HEADER, &check.to_le_bytes())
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
