//! The small file next to each slot of KH1, with what the list of the game says about it.

use super::letters::Letters;
use super::{FIRST_CHARACTER, Kh1, MUNNY, ROOM, Summary, WORLD, WORLDS, name_of};
use crate::bytes::{number, part, put, put_number, u32_at};
use crate::games::{at_clock, wide};

pub(crate) const PREVIEW_LENGTH: usize = 0x400;

const VERSION: usize = 0x04;
const LEVEL: usize = 0x08;
const MUNNY_HERE: usize = 0x0C;
const TIME: usize = 0x10;
const PLACE_LENGTH: usize = 0x24;
const WORLD_HERE: usize = 0x3C;
const ROOM_HERE: usize = 0x3E;

/// What the first version of Japan has in the place of the version.
const FIRST_OF_JAPAN: u32 = 120_020_121;

/// What is different in each version.
struct List {
    place: usize,
    difficulty: Option<usize>,
    has_japanese: bool,
}

impl Kh1 {
    fn list(&self, preview: &[u8]) -> List {
        if self.is_final_mix {
            return List {
                place: 0x14,
                difficulty: Some(0x38),
                has_japanese: true,
            };
        }
        if u32_at(preview, VERSION) == Some(FIRST_OF_JAPAN) {
            return List {
                place: 0x14,
                difficulty: None,
                has_japanese: true,
            };
        }
        List {
            place: 0x18,
            difficulty: Some(0x14),
            has_japanese: false,
        }
    }

    /// The small file says what its slot has now. The time and the place are only in it.
    pub(crate) fn update_preview(&self, preview: &mut [u8], slot: &[u8]) -> Option<()> {
        let list = self.list(preview);
        let mut copies = vec![(FIRST_CHARACTER, 1, LEVEL, 4), (MUNNY, 4, MUNNY_HERE, 4)];
        if let Some(place) = list.difficulty {
            copies.push((self.difficulty, 4, place, 4));
        }
        // PlayStation 2 leaves them at zero.
        if Letters::of(list.name(preview)?) == Letters::Own {
            copies.push((WORLD, 2, WORLD_HERE, 2));
            copies.push((ROOM, 2, ROOM_HERE, 2));
        }
        for (from, from_length, to, to_length) in copies {
            put_number(preview, to, to_length, number(slot, from, from_length)?)?;
        }
        Some(())
    }

    /// The same for a slot that comes from another place. `other` is its small file there, if it has
    /// one. Without the name of the place, the list says the world. `clock` is how many each one counts
    /// in a second.
    pub(crate) fn take_preview(
        &self,
        preview: &mut [u8],
        slot: &[u8],
        other: Option<&[u8]>,
        clock: (u32, u32),
    ) -> Option<()> {
        let list = self.list(preview);
        let time = other.and_then(|it| u32_at(it, TIME));
        let time = time.and_then(|time| at_clock(time, clock));
        let letters = Letters::of(list.name(preview)?);
        let fits = |name: &Vec<u8>| {
            let can_show = list.has_japanese || !wide::are_japanese(name);
            can_show && (1..PLACE_LENGTH).contains(&name.len())
        };
        let world = || letters.write(name_of(WORLDS, *slot.get(WORLD)?)?);
        let name = other.and_then(|it| letters.take(self.list(it).name(it)?));
        let mut name = name.filter(fits).or_else(world).unwrap_or_default();
        name.resize(PLACE_LENGTH, 0);
        put(preview, list.place, &name)?;
        put_number(preview, TIME, 4, time.unwrap_or_default())?;
        self.update_preview(preview, slot)
    }

    /// What the small file knows better than its slot. `frames` is how many there are in a second.
    pub(crate) fn read_preview(&self, summary: &mut Summary, preview: &[u8], frames: u32) {
        summary.seconds = u32_at(preview, TIME).map(|time| time / frames);
        let place = self.list(preview).name(preview);
        let place = place.and_then(|name| Letters::of(name).read(name));
        if let Some(place) = place.filter(|name| !name.is_empty()) {
            summary.place = Some(place);
        }
    }
}

impl List {
    /// The name of the place, in the language and with the letters of the game.
    fn name<'a>(&self, preview: &'a [u8]) -> Option<&'a [u8]> {
        let text = part(preview, self.place, PLACE_LENGTH)?;
        text.split(|byte| *byte == 0).next()
    }
}
