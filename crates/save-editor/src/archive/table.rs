//! The list of files that the games have on a computer, on Nintendo Switch and on PlayStation 4.
//! First there is a table with their names, and then the same room for each one.

use std::ops::Range;

use super::{Inner, png};
use crate::bytes::{i64_at, name, part, put, size_at};
use crate::error::{EditError, Result};
use crate::kind::Kind;

/// How many files each game has.
const GAMES: [(usize, Kind); 5] = [
    (200, Kind::Kh1),
    (100, Kind::Kh2),
    (100, Kind::ReCom),
    (100, Kind::Bbs),
    (100, Kind::Ddd),
];

/// How long is what the list says of each file.
const COMPUTER_ENTRY: usize = 0x158;
const CONSOLE_ENTRY: usize = 0x58;
const NAME_LENGTH: usize = 0x40;
const CREATED: usize = 0x40;
const MODIFIED: usize = 0x48;
const LENGTH: usize = 0x50;
/// The whole list is a multiple of this.
const BLOCK: usize = 0x400;

#[derive(Debug)]
pub(super) struct Table {
    /// Where the list is inside the file.
    place: Range<usize>,
    /// The mark of the account. A console does not have it.
    mark: usize,
    /// How long is what it says of each file.
    entry: usize,
    count: usize,
    pub(super) room: usize,
    key: Option<Key>,
}

/// A computer hides the first bytes. The key is there, because what it hides at the end is zero.
#[derive(Debug)]
struct Key([u8; 16]);

impl Key {
    const HIDDEN: Range<usize> = 0x10..0x100;

    fn find(list: &[u8]) -> Option<Self> {
        let key = part(list, Self::HIDDEN.end - 16, 16)?;
        key.try_into().ok().map(Self)
    }

    /// The same step hides the bytes and shows them.
    fn apply(&self, list: &mut [u8]) {
        for (byte, key) in list[Self::HIDDEN].iter_mut().zip(self.0.iter().cycle()) {
            *byte ^= key;
        }
    }
}

fn length(mark: usize, entry: usize, count: usize, room: usize) -> usize {
    (mark + count * (entry + room)).next_multiple_of(BLOCK)
}

impl Table {
    /// Whether a file that is not a picture is as long as the one of a game.
    pub(super) fn has_length(bytes: u64) -> bool {
        let mut games = GAMES.iter();
        games.any(|(count, kind)| length(0, CONSOLE_ENTRY, *count, kind.room()) as u64 == bytes)
    }

    /// Leaves the names of the files in sight.
    pub(super) fn find(bytes: &mut [u8]) -> Option<(Self, Vec<Inner>)> {
        let picture = png::find(bytes);
        let (mark, entry) = if picture.is_some() {
            (0x10, COMPUTER_ENTRY)
        } else {
            (0, CONSOLE_ENTRY)
        };
        let place = picture.clone().unwrap_or(0..bytes.len());
        let mut games = GAMES.iter().map(|(count, kind)| (*count, kind.room()));
        let (count, room) =
            games.find(|(count, room)| length(mark, entry, *count, *room) == place.len())?;
        let list = &mut bytes[place.clone()];
        let key = match picture {
            Some(_) => Some(Key::find(list)?),
            None => None,
        };
        if let Some(key) = &key {
            key.apply(list);
        }
        let table = Self {
            place,
            mark,
            entry,
            count,
            room,
            key,
        };
        let files = (0..count).filter_map(|index| table.file(bytes, index));
        let files = files.collect();
        Some((table, files))
    }

    fn entry(&self, index: usize) -> usize {
        self.place.start + self.mark + index * self.entry
    }

    fn data(&self, index: usize) -> usize {
        self.place.start + self.mark + self.count * self.entry + index * self.room
    }

    fn file(&self, bytes: &[u8], index: usize) -> Option<Inner> {
        let entry = part(bytes, self.entry(index), self.entry)?;
        let length = size_at(entry, LENGTH).filter(|length| *length <= self.room)?;
        let start = self.data(index);
        let name = name(&entry[..NAME_LENGTH])?;
        let modified = i64_at(entry, MODIFIED);
        Some(Inner::whole(name, modified, start..start + length))
    }

    pub(super) fn replace(
        &self,
        bytes: &mut [u8],
        file: &mut Inner,
        data: &[u8],
        now: i64,
    ) -> Result<()> {
        let start = file.parts[0].start;
        let index = (start - self.data(0)) / self.room;
        let length = file.parts[0].len().max(data.len());
        self.write(bytes, index, data, length, now)
            .ok_or(EditError::TooLarge)?;
        *file = Inner::whole(&file.name, Some(now), start..start + length);
        Ok(())
    }

    /// The places without a file.
    pub(super) fn free(&self, bytes: &[u8]) -> impl Iterator<Item = usize> {
        (0..self.count).filter(|index| {
            let entry = part(bytes, self.entry(*index), self.entry);
            entry.is_some_and(|entry| entry.iter().all(|byte| *byte == 0))
        })
    }

    pub(super) fn add(
        &self,
        bytes: &mut [u8],
        index: usize,
        name: &str,
        data: &[u8],
        now: i64,
    ) -> Option<Inner> {
        let entry = self.entry(index);
        (name.len() < NAME_LENGTH).then_some(())?;
        put(bytes, entry, name.as_bytes())?;
        put(bytes, entry + CREATED, &now.to_le_bytes())?;
        self.write(bytes, index, data, data.len(), now)?;
        self.file(bytes, index)
    }

    /// The end of its room may have something of a save that was there before.
    fn write(
        &self,
        bytes: &mut [u8],
        index: usize,
        data: &[u8],
        length: usize,
        now: i64,
    ) -> Option<()> {
        (length <= self.room).then_some(())?;
        let (entry, start) = (self.entry(index), self.data(index));
        put(bytes, entry + MODIFIED, &now.to_le_bytes())?;
        let length = u32::try_from(length).ok()?;
        put(bytes, entry + LENGTH, &length.to_le_bytes())?;
        bytes.get_mut(start..start + self.room)?.fill(0);
        put(bytes, start, data)
    }

    pub(super) fn finish(&self, bytes: &mut [u8]) {
        if let Some(key) = &self.key {
            key.apply(&mut bytes[self.place.clone()]);
            png::check(bytes, &self.place);
        }
    }
}
