//! Kingdom Hearts III, with what Re Mind added.

use super::{DIFFICULTIES, Game, Summary, unreal_date};
use crate::bytes::{crc32, name, number, part, put, size_at, u32_at};
use crate::field::{Field, Section};

/// How every file of this game starts.
pub(crate) const MARK: &[u8] = b"S@vE";
const HEADER: usize = 0x10;
/// What goes after the header in the last version of the game.
const BODY: usize = 0x94_F4D8;
pub(crate) const LENGTH: usize = HEADER + BODY;
/// The first version had less.
pub(crate) const SHORTEST: usize = 0x94_E8E0;
/// The same file also keeps the settings.
const SETTINGS: usize = 0x7B08;
/// Everything that the list of saves shows is before this. The rest are photos.
pub(crate) const START: usize = 0xC000;

const CHECK: usize = 0x0C;
const DIFFICULTY: usize = 0x14;
const TIME: usize = 0x20;
const MUNNY: usize = 0x28;
const LEVEL: usize = 0x2C;
const DATE: usize = 0x58;
/// Such as `/Game/Levels/he/he_01/he_01`.
const MAP: usize = 0xBBA0;
const MAPS: &str = "/Game/Levels/";

const WORLDS: [(&str, &str); 19] = [
    ("bt", "Scala ad Caelum"),
    ("bx", "San Fransokyo"),
    ("ca", "The Caribbean"),
    ("di", "Destiny Islands"),
    ("dp", "Land of Departure"),
    ("dw", "Realm of Darkness"),
    ("ew", "The Final World"),
    ("fz", "Arendelle"),
    ("gm", "World Map"),
    ("he", "Olympus"),
    ("kg", "Keyblade Graveyard"),
    ("mi", "Monstropolis"),
    ("po", "100 Acre Wood"),
    ("ra", "Kingdom of Corona"),
    ("rg", "Radiant Garden"),
    ("ts", "Toy Box"),
    ("tt", "Twilight Town"),
    ("wm", "World Map"),
    ("yt", "The Mysterious Tower"),
];

/// What a file that starts like one of this game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Version {
    Last,
    Other,
    Settings,
}

pub(crate) fn version(data: &[u8]) -> Option<Version> {
    Some(match size_at(data, 4)? {
        BODY => Version::Last,
        SETTINGS => Version::Settings,
        _ => Version::Other,
    })
}

pub(crate) struct Kh3;

impl Game for Kh3 {
    fn id(&self) -> &'static str {
        "kh3-remind"
    }

    fn length(&self) -> usize {
        LENGTH
    }

    fn date(&self, data: &[u8]) -> Option<i64> {
        unreal_date(data, DATE)
    }

    fn is_complete(&self, data: &[u8]) -> bool {
        is_right(data)
    }

    fn sections(&self) -> Vec<Section> {
        // The munny and the experience are not here: nobody knows the limits that the game has.
        let difficulty = Field::byte("difficulty", &[DIFFICULTY], 0..=3).one_of(&DIFFICULTIES);
        let level = Field::byte("level", &[LEVEL], 1..=99);
        vec![
            Section::new("general", vec![difficulty]),
            Section::new("character", vec![level]),
        ]
    }

    fn summary(&self, data: &[u8]) -> Summary {
        Summary {
            level: number(data, LEVEL, 1),
            munny: u32_at(data, MUNNY),
            seconds: u32_at(data, TIME),
            place: world(data).map(str::to_owned),
            ..Summary::default()
        }
    }

    fn seal(&self, data: &mut [u8]) -> Option<()> {
        let check = check(data)?;
        put(data, CHECK, &check.to_le_bytes())
    }
}

fn world(data: &[u8]) -> Option<&'static str> {
    let map = name(part(data, MAP, 0x100)?)?;
    let code = map.strip_prefix(MAPS)?.split('/').next()?;
    let mut worlds = WORLDS.iter();
    worlds.find(|(id, _)| *id == code).map(|(_, name)| *name)
}

fn check(data: &[u8]) -> Option<u32> {
    Some(crc32(&[part(data, HEADER, BODY)?]))
}

fn is_right(data: &[u8]) -> bool {
    check(data).is_some_and(|check| u32_at(data, CHECK) == Some(check))
}
