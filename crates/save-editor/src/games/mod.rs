//! What is different in the saves of each game.

pub(crate) mod bbs;
mod days;
pub(crate) mod ddd;
pub(crate) mod ds;
mod items;
pub(crate) mod kh02;
pub(crate) mod kh1;
pub(crate) mod kh2;
pub(crate) mod kh3;
mod letters;
pub(crate) mod melody;
mod recoded;
pub(crate) mod recom;

use serde::Serialize;

use crate::bytes::i64_at;
use crate::field::Section;
use crate::kind::Kind;

/// The names of a world, or of anything else that has a number.
type Names = [(u8, &'static str)];

/// From the easiest one. Most games number them like this.
const DIFFICULTIES: [(u32, &str); 4] = [
    (0, "beginner"),
    (1, "standard"),
    (2, "proud"),
    (3, "critical"),
];

/// What helps the player to know which save it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub level: Option<u32>,
    pub munny: Option<u32>,
    /// The time of play.
    pub seconds: Option<u32>,
    pub place: Option<String>,
    /// In the games that have several.
    pub character: Option<&'static str>,
    /// The one of the story, in 358/2 Days.
    pub day: Option<u32>,
}

pub(crate) fn sections(kind: Kind) -> Vec<Section> {
    match kind {
        Kind::Kh1 => kh1::sections(),
        Kind::ReCom => recom::sections(),
        Kind::Kh2 => kh2::sections(),
        Kind::Bbs => bbs::sections(),
        Kind::Ddd => ddd::sections(&ddd::COMPUTER),
        Kind::Ddd3ds => ddd::sections(&ddd::NINTENDO_3DS),
        Kind::Kh02 => kh02::sections(),
        Kind::Kh3 => kh3::sections(),
        Kind::Melody => melody::sections(),
        Kind::Days => days::sections(),
        Kind::Recoded => recoded::sections(),
    }
}

/// `preview` is the small file that only KH1 has for each slot.
pub(crate) fn summary(kind: Kind, data: &[u8], preview: Option<&[u8]>) -> Summary {
    match kind {
        Kind::Kh1 => kh1::summary(data, preview),
        Kind::ReCom => recom::summary(data),
        Kind::Kh2 => kh2::summary(data),
        Kind::Bbs => bbs::summary(data),
        Kind::Ddd => ddd::summary(data, &ddd::COMPUTER),
        Kind::Ddd3ds => ddd::summary(data, &ddd::NINTENDO_3DS),
        Kind::Kh02 => kh02::summary(data),
        Kind::Kh3 => kh3::summary(data),
        Kind::Melody => melody::summary(data),
        Kind::Days => days::summary(data),
        Kind::Recoded => recoded::summary(data),
    }
}

/// When it was saved, in Unix seconds, for the games that write it inside. It is the time of the
/// clock that the player saw.
pub(crate) fn date(kind: Kind, data: &[u8]) -> Option<i64> {
    /// From the year 1, as Unreal counts.
    const UNIX: i64 = 62_135_596_800;
    const SECOND: i64 = 10_000_000;
    let at = match kind {
        Kind::Kh02 => kh02::DATE,
        Kind::Kh3 => kh3::DATE,
        _ => return None,
    };
    let date = i64_at(data, at)? / SECOND - UNIX;
    (date > 0).then_some(date)
}

/// Writes again the check that some games have. Without it, the game says that the save is damaged.
pub(crate) fn seal(kind: Kind, data: &mut [u8]) -> Option<()> {
    match kind {
        Kind::ReCom => recom::seal(data),
        Kind::Kh2 => kh2::seal(data),
        Kind::Bbs => bbs::seal(data),
        Kind::Kh02 => kh02::seal(data),
        Kind::Kh3 => kh3::seal(data),
        Kind::Days => ds::DAYS.seal(data),
        Kind::Recoded => ds::RECODED.seal(data),
        // The one of Melody of Memory is in another file.
        Kind::Kh1 | Kind::Ddd | Kind::Ddd3ds | Kind::Melody => Some(()),
    }
}

/// Whether its own check is right. The ones that are not here are looked at when they are opened.
pub(crate) fn is_complete(kind: Kind, data: &[u8]) -> bool {
    kind != Kind::Kh3 || kh3::is_right(data)
}

/// Without what is after the end of the save.
pub(crate) fn useful(kind: Kind, data: &[u8]) -> &[u8] {
    let length = match kind {
        Kind::Bbs => bbs::LENGTH,
        Kind::Kh3 => kh3::LENGTH,
        Kind::Days => ds::DAYS.length,
        Kind::Recoded => ds::RECODED.length,
        _ => data.len(),
    };
    data.get(..length).unwrap_or(data)
}

/// The save as it is in a file of its own.
pub(crate) fn alone(kind: Kind, data: Vec<u8>) -> Option<Vec<u8>> {
    match kind {
        Kind::Melody => melody::without_table(&data),
        Kind::Days => ds::DAYS.cartridge(useful(kind, &data)),
        Kind::Recoded => ds::RECODED.cartridge(useful(kind, &data)),
        _ => Some(data),
    }
}

fn name_of(names: &Names, number: u8) -> Option<&'static str> {
    let mut names = names.iter();
    names.find(|(id, _)| *id == number).map(|(_, name)| *name)
}
