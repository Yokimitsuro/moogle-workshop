//! In this game, each number has the bytes that it needs, so nothing has a fixed place. Here a save
//! is the numbers that the editor knows, one after the other, and then what the game wrote.

use std::ops::Range;

use super::names::{LEVELS, MATERIALS, MOOGLE_LEVELS, SONGS, TEAMS, USABLE};
use super::pack::{self, Value, YES};
use crate::bytes::{numbers, part};

/// What a save has first, here. In the second one, something that is needed is not there.
pub(crate) const MARK: &[u8; 4] = b"MoM+";
pub(crate) const OTHER_MARK: &[u8; 4] = b"MoM-";

/// The order of the numbers.
pub(super) const SECONDS: usize = 0;
pub(super) const MOOGLE: usize = 1;
pub(super) const TEAM: usize = 2;
pub(super) const ITEM: usize = TEAM + TEAMS.len();
pub(super) const MATERIAL: usize = ITEM + USABLE.len();
pub(super) const SONG: usize = MATERIAL + MATERIALS.len();
const COUNT: usize = SONG + SONGS.len();
const START: usize = place(COUNT);

/// Where a number is.
pub(super) const fn place(index: usize) -> usize {
    MARK.len() + index * 4
}

/// What a number means.
enum Meaning {
    Amount {
        /// Whether the player ever had one. A new one has to say so.
        known: Range<usize>,
    },
    /// The game only keeps the experience. These are the ones where each level starts.
    Level(Vec<u32>),
}

struct Found {
    at: Range<usize>,
    now: u32,
    meaning: Meaning,
}

impl Found {
    fn of_level(experience: Value, starts: Vec<u32>) -> Option<Self> {
        Some(Self {
            at: experience.place()?,
            now: experience.number()?,
            meaning: Meaning::Level(starts),
        })
    }

    fn of_item(item: Value) -> Option<Self> {
        let amount = item.get("possessionNumber")?;
        let known = item.get("isObtained")?.place()?;
        Some(Self {
            at: amount.place()?,
            now: amount.number()?,
            meaning: Meaning::Amount { known },
        })
    }

    fn shown(&self) -> u32 {
        match &self.meaning {
            Meaning::Amount { .. } => self.now,
            Meaning::Level(starts) => {
                let passed = starts.iter().filter(|start| **start <= self.now);
                u32::try_from(passed.count()).unwrap_or_default()
            }
        }
    }

    /// What goes in the save for a new number, and where.
    fn write(&self, shown: u32) -> Option<Vec<(Range<usize>, Vec<u8>)>> {
        let (value, known) = match &self.meaning {
            Meaning::Amount { known } => (shown, (shown > 0).then(|| (known.clone(), vec![YES]))),
            Meaning::Level(starts) => {
                let index = usize::try_from(shown).ok()?.checked_sub(1)?;
                (*starts.get(index)?, None)
            }
        };
        let number = (self.at.clone(), pack::number(value));
        Some(known.into_iter().chain([number]).collect())
    }
}

/// All but the time of play, in order.
fn find(save: Value) -> Option<Vec<Found>> {
    let moogle = save.get("itemMixInfo")?.get("moogleExp")?;
    let moogle = Found::of_level(moogle, MOOGLE_LEVELS.to_vec())?;
    let teams = save.get("partyInfo")?.get("parties")?;
    let teams = TEAMS.iter().enumerate().map(|(index, (id, _))| {
        let starts = LEVELS.iter().map(|level| level[index]);
        let experience = teams.get_number(*id)?.get("exp")?;
        Found::of_level(experience, starts.collect())
    });
    let items = save.get("itemInfo")?;
    let (usable, materials) = (items.get("msItems")?, items.get("mixItems")?);
    let of = |list: Value<'_>, id: u32| Found::of_item(list.get_number(id)?);
    let usable = USABLE.iter().map(|(id, _)| of(usable, *id));
    let songs = MATERIALS.iter().chain(&SONGS);
    let materials = songs.map(|(id, _)| of(materials, *id));
    let all = [Some(moogle)].into_iter().chain(teams);
    all.chain(usable).chain(materials).collect()
}

fn seconds(save: Value) -> Option<u32> {
    let seconds = save.get("userInfo")?.get("playTimeDouble")?.decimal()?;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the closest number is enough"
    )]
    Some(seconds as u32)
}

/// `None` when it is not a save of this game.
pub(super) fn with_table(save: &[u8]) -> Option<Vec<u8>> {
    let all = Value::whole(save)?;
    all.get("itemInfo").and(all.get("partyInfo"))?;
    let Some((found, seconds)) = find(all).zip(seconds(all)) else {
        return Some([OTHER_MARK, save].concat());
    };
    let numbers = [seconds].into_iter().chain(found.iter().map(Found::shown));
    let numbers: Vec<_> = numbers.flat_map(u32::to_le_bytes).collect();
    Some([MARK, &numbers[..], save].concat())
}

/// What the game has to read. Only the numbers that are different change.
pub(crate) fn without_table(data: &[u8]) -> Option<Vec<u8>> {
    let save = data.strip_prefix(MARK).and(data.get(START..))?;
    let found = find(Value::whole(save)?)?;
    let table = numbers(part(data, place(MOOGLE), START - place(MOOGLE))?);
    let different = found.iter().zip(table);
    let different = different.filter(|(found, number)| found.shown() != *number);
    let changes: Option<Vec<_>> = different
        .map(|(found, number)| found.write(number))
        .collect();
    let mut changes: Vec<_> = changes?.into_iter().flatten().collect();
    changes.sort_by_key(|(at, _)| at.start);
    let mut result = save.to_vec();
    for (at, bytes) in changes.into_iter().rev() {
        result.splice(at, bytes);
    }
    Some(result)
}
