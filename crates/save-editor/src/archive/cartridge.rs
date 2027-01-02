//! What a cartridge of Nintendo DS keeps, or the same file in an emulator or in Days for PC: the
//! title of the game, and two copies of each save.

use std::ops::Range;

use super::Inner;
use crate::bytes::{part, put};
use crate::error::{EditError, Result};
use crate::games::ds::{ALL, Ds, EMPTY, FIRST};

/// No cartridge keeps more, not even with what some programs add at the end.
const LONGEST: u64 = 0x10_0000;
const TITLE: usize = 0x20;

#[derive(Debug)]
pub(super) struct Cartridge(pub(super) &'static Ds);

fn game_of(bytes: &[u8]) -> Option<&'static Ds> {
    let title = part(bytes, 0, TITLE)?;
    let mut games = ALL.into_iter();
    games.find(|game| title == game.title.repeat(4))
}

/// From its first bytes.
pub(super) fn can_be(start: &[u8], length: u64) -> bool {
    length <= LONGEST && game_of(start).is_some()
}

impl Cartridge {
    pub(super) fn find(bytes: &[u8]) -> Option<(Self, Vec<Inner>)> {
        let cartridge = Self(game_of(bytes)?);
        let slots = 0..usize::from(cartridge.0.slots);
        let files = slots.filter_map(|slot| cartridge.read(bytes, slot));
        let files = files.collect();
        Some((cartridge, files))
    }

    fn place(&self, slot: usize, copy: usize) -> Range<usize> {
        let start = FIRST + (slot * 2 + copy) * self.0.room;
        start..start + self.0.room
    }

    fn read(&self, bytes: &[u8], slot: usize) -> Option<Inner> {
        let places = [0, 1].map(|copy| self.place(slot, copy));
        let first = bytes.get(places[0].clone())?;
        // A cartridge that is new has only ones.
        let is_empty = [0, 0xFF]
            .iter()
            .any(|byte| first[..EMPTY] == [*byte; EMPTY]);
        if is_empty {
            return None;
        }
        let second = bytes.get(places[1].clone()).unwrap_or_default();
        let used = usize::from(self.0.needs_second(first, second));
        let place = self.place(slot, used);
        let name = format!("{}{:02}", self.0.name, slot + 1);
        Some(Inner::whole(&name, None, place))
    }

    fn write(&self, bytes: &mut [u8], slot: usize, save: &[u8]) -> Result<()> {
        let last = self.place(slot, 1);
        if save.len() > self.0.room || last.end > bytes.len() {
            return Err(EditError::TooLarge);
        }
        let mut places = [0, 1].map(|copy| self.place(slot, copy)).into_iter();
        let written = places.try_for_each(|place| put(bytes, place.start, save));
        written.ok_or(EditError::TooLarge)
    }

    pub(super) fn replace(&self, bytes: &mut [u8], file: &Inner, save: &[u8]) -> Result<()> {
        let slot = self.slot_of(&file.name).ok_or(EditError::NoSlot)?;
        self.write(bytes, slot, save)
    }

    pub(super) fn add(&self, bytes: &mut [u8], name: &str, save: &[u8]) -> Result<Inner> {
        let slot = self.slot_of(name).ok_or(EditError::Full)?;
        self.write(bytes, slot, save)?;
        Ok(Inner::whole(name, None, self.place(slot, 0)))
    }

    fn slot_of(&self, name: &str) -> Option<usize> {
        let number: usize = name.strip_prefix(self.0.name)?.parse().ok()?;
        let slot = number.checked_sub(1)?;
        (slot < usize::from(self.0.slots)).then_some(slot)
    }
}
