//! Melody of Memory.

mod cover;
mod names;
mod pack;
mod table;

pub(crate) use cover::{COPY, Cover, is_locked};
pub(crate) use table::{MARK, OTHER_MARK};

use super::{Game, Summary};
use crate::bytes::u32_at;
use crate::field::{Field, Section};
use names::{LEVELS, MATERIALS, MOOGLE_LEVELS, SONGS, TEAMS, USABLE};
use table::{ITEM, MATERIAL, MOOGLE, SECONDS, SONG, TEAM, place, without_table};

/// The most that the game keeps.
const MOST: u32 = 999;

type Items = [(u32, &'static str)];

fn items(list: &'static Items, first: usize) -> Vec<Field> {
    let fields = list.iter().enumerate().map(|(index, (id, name))| {
        let field = Field::long("count", &[place(first + index)], 0..=MOST);
        field.named(name).of(format_args!("item.{id}"))
    });
    fields.collect()
}

pub(crate) struct Melody;

impl Game for Melody {
    fn id(&self) -> &'static str {
        "kh-melody-of-memory"
    }

    /// Each one has its own.
    fn length(&self) -> usize {
        0
    }

    fn useful<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        data
    }

    fn alone(&self, data: Vec<u8>) -> Option<Vec<u8>> {
        without_table(&data)
    }

    fn sections(&self) -> Vec<Section> {
        let teams = TEAMS.iter().enumerate().map(|(index, (id, name))| {
            let field = Field::long(
                "team-level",
                &[place(TEAM + index)],
                1..=LEVELS.len() as u32,
            );
            field.named(name).of(format_args!("team.{id}"))
        });
        let moogle = Field::long(
            "moogle-level",
            &[place(MOOGLE)],
            1..=MOOGLE_LEVELS.len() as u32,
        );
        vec![
            Section::new("general", vec![moogle]),
            Section::new("teams", teams.collect()),
            Section::new("stage-items", items(&USABLE, ITEM)),
            Section::new("materials", items(&MATERIALS, MATERIAL)),
            Section::new("song-materials", items(&SONGS, SONG)),
        ]
    }

    fn summary(&self, data: &[u8]) -> Summary {
        Summary {
            seconds: u32_at(data, place(SECONDS)),
            ..Summary::default()
        }
    }
}
