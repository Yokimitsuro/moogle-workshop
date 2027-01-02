//! Kingdom Hearts III, with what Re Mind added.

use std::iter;

use super::{DIFFICULTIES, Game, Summary, unreal_date};
use crate::bytes::{crc32, name, number, part, put, size_at, u32_at};
use crate::field::{Field, Section};

/// How every file of this game starts.
pub(crate) const MARK: &[u8] = b"S@vE";
const HEADER: usize = 0x10;
/// The first version of the game had the shortest ones.
pub(crate) const SHORTEST: usize = 0x94_E8E0;
pub(crate) const LONGEST: usize = HEADER + LAST.body;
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

/// How long the save is without its header.
fn body(data: &[u8]) -> Option<usize> {
    size_at(data, 4)
}

pub(crate) fn is_settings(data: &[u8]) -> bool {
    body(data) == Some(SETTINGS)
}

pub(crate) struct Kh3 {
    body: usize,
    /// The empty bytes after the name of each part.
    spare: usize,
}

/// The one of a computer and of Nintendo Switch 2.
pub(crate) const LAST: Kh3 = Kh3 {
    body: 0x94_F4D8,
    spare: 8,
};
/// The last version of PlayStation 4 only has less room in its parts. The rest is the same.
pub(crate) const PLAYSTATION_4: Kh3 = Kh3 {
    body: 0x94_F2F8,
    spare: 0,
};

/// Where the name of the first part is. It is a number, and each version of the game has its own.
const FIRST_NAME: usize = 0xCAB8;
const NAME: usize = 8;
/// How many parts there are, and how long each one is without the empty bytes.
const PARTS: [(usize, usize); 2] = [(30, 0x3328), (30, 0xC50)];

impl Kh3 {
    pub(crate) fn is_version_of(&self, data: &[u8]) -> bool {
        body(data) == Some(self.body)
    }

    fn check(&self, data: &[u8]) -> Option<u32> {
        Some(crc32(&[part(data, HEADER, self.body)?]))
    }

    fn names(&self) -> impl Iterator<Item = usize> {
        let lengths = PARTS
            .iter()
            .flat_map(|(count, length)| iter::repeat_n(*length, *count));
        lengths.scan(FIRST_NAME, |next, length| {
            let name = *next;
            *next += length + self.spare;
            Some(name)
        })
    }

    /// The same save for the game of `to`. `old` is one of that game, and says its version and how it
    /// calls each part.
    pub(crate) fn turn(&self, data: &[u8], to: &Self, old: &[u8]) -> Option<Vec<u8>> {
        let mut new = old.get(..HEADER)?.to_vec();
        let mut done = HEADER;
        for (name, other) in self.names().zip(to.names()) {
            new.extend(data.get(done..name)?);
            new.extend(part(old, other, NAME)?);
            new.resize(new.len() + to.spare, 0);
            done = name + NAME + self.spare;
        }
        new.extend(data.get(done..self.length())?);
        (new.len() == to.length()).then_some(new)
    }
}

impl Game for Kh3 {
    fn id(&self) -> &'static str {
        "kh3-remind"
    }

    fn length(&self) -> usize {
        HEADER + self.body
    }

    fn date(&self, data: &[u8]) -> Option<i64> {
        unreal_date(data, DATE)
    }

    fn is_complete(&self, data: &[u8]) -> bool {
        let check = self.check(data);
        check.is_some_and(|check| u32_at(data, CHECK) == Some(check))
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
        let check = self.check(data)?;
        put(data, CHECK, &check.to_le_bytes())
    }
}

fn world(data: &[u8]) -> Option<&'static str> {
    let map = name(part(data, MAP, 0x100)?)?;
    let code = map.strip_prefix(MAPS)?.split('/').next()?;
    let mut worlds = WORLDS.iter();
    worlds.find(|(id, _)| *id == code).map(|(_, name)| *name)
}
