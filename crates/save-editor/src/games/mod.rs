//! What is different in the saves of each game.

pub(crate) mod bbs;
pub(crate) mod ddd;
mod items;
pub(crate) mod kh1;
pub(crate) mod kh2;
mod letters;
pub(crate) mod recom;

use serde::Serialize;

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
}

pub(crate) fn sections(kind: Kind) -> Vec<Section> {
    match kind {
        Kind::Kh1 => kh1::sections(),
        Kind::ReCom => recom::sections(),
        Kind::Kh2 => kh2::sections(),
        Kind::Bbs => bbs::sections(),
        Kind::Ddd => ddd::sections(&ddd::COMPUTER),
        Kind::Ddd3ds => ddd::sections(&ddd::NINTENDO_3DS),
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
    }
}

/// Writes again the check that some games have. Without it, the game says that the save is damaged.
pub(crate) fn seal(kind: Kind, data: &mut [u8]) -> Option<()> {
    match kind {
        Kind::ReCom => recom::seal(data),
        Kind::Kh2 => kh2::seal(data),
        Kind::Bbs => bbs::seal(data),
        Kind::Kh1 | Kind::Ddd | Kind::Ddd3ds => Some(()),
    }
}

/// Without what the computer adds at the end and the consoles do not have.
pub(crate) fn useful(kind: Kind, data: &[u8]) -> &[u8] {
    let length = if kind == Kind::Bbs {
        bbs::LENGTH
    } else {
        data.len()
    };
    data.get(..length).unwrap_or(data)
}

fn name_of(names: &Names, number: u8) -> Option<&'static str> {
    let mut names = names.iter();
    names.find(|(id, _)| *id == number).map(|(_, name)| *name)
}
