//! What is different in the saves of each game.

pub(crate) mod bbs;
pub(crate) mod com;
pub(crate) mod days;
pub(crate) mod ddd;
mod decks;
pub(crate) mod ds;
mod items;
pub(crate) mod kh02;
pub(crate) mod kh1;
pub(crate) mod kh2;
pub(crate) mod kh3;
pub(crate) mod melody;
pub(crate) mod recoded;
pub(crate) mod recom;
mod wide;

use serde::Serialize;
use std::ops::RangeInclusive;

use crate::bytes::i64_at;
use crate::field::Section;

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

/// What the editor knows of a kind of save. Each game only says what is different in it.
pub(crate) trait Game: Sync {
    /// The one in the catalog of the application, when it is there.
    fn id(&self) -> &'static str;

    /// How long a save is, without what some consoles leave after it.
    fn length(&self) -> usize;

    /// How long a new one is, when the game leaves room after it.
    fn new_length(&self) -> usize {
        self.length()
    }

    /// The room of each save in the file where the game keeps all of them.
    fn room(&self) -> Option<usize> {
        None
    }

    /// The numbers that a new save can have in its name. None when it has to take the place of another.
    fn numbers(&self) -> Option<RangeInclusive<u16>> {
        None
    }

    /// The number that the player sees in the game.
    fn shown(&self, number: u16) -> u16 {
        number
    }

    fn sections(&self) -> Vec<Section>;

    fn summary(&self, data: &[u8]) -> Summary;

    /// When it was saved, in Unix seconds, if the save says it. It is the time of the clock that the
    /// player saw.
    fn date(&self, _data: &[u8]) -> Option<i64> {
        None
    }

    /// Writes again the check that some games have. Without it, the game says that it is damaged.
    fn seal(&self, _data: &mut [u8]) -> Option<()> {
        Some(())
    }

    /// Whether its own check is right, in the ones that are so long that opening them does not say it.
    fn is_complete(&self, _data: &[u8]) -> bool {
        true
    }

    /// Without what is after the end of the save.
    fn useful<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        data.get(..self.length()).unwrap_or(data)
    }

    /// The first bytes of a new save. One that takes the place of another leaves the ones of that one.
    fn header(&self) -> &[u8] {
        &[]
    }

    /// Writes the names of the player with the letters of `other`, a save of the place where it goes.
    fn use_letters_of(&self, _data: &mut [u8], _other: &[u8]) -> Option<()> {
        Some(())
    }

    /// Changes the time of play to the clock of the place where it goes, that has saves with `header`.
    fn fit_clock(&self, _data: &mut [u8], _header: &[u8]) -> Option<()> {
        Some(())
    }

    /// The save as it is in a file of its own.
    fn alone(&self, data: Vec<u8>) -> Option<Vec<u8>> {
        Some(data)
    }
}

/// The same time of play for a clock that counts more or less in a second.
fn at_clock(time: u32, (from, to): (u32, u32)) -> Option<u32> {
    u32::try_from(u64::from(time) * u64::from(to) / u64::from(from)).ok()
}

/// The games made with Unreal count from the year 1.
fn unreal_date(data: &[u8], at: usize) -> Option<i64> {
    const UNIX: i64 = 62_135_596_800;
    const SECOND: i64 = 10_000_000;
    let date = i64_at(data, at)? / SECOND - UNIX;
    (date > 0).then_some(date)
}

fn name_of(names: &Names, number: u8) -> Option<&'static str> {
    let mut names = names.iter();
    names.find(|(id, _)| *id == number).map(|(_, name)| *name)
}
