//! The list of files that the games have on a computer, on Nintendo Switch and on PlayStation 4.
//! First there is a table with their names, and then the same room for each one.

use std::ops::Range;

use super::store::{SUM, Store};
use super::{Inner, hidden, png};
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

/// How many files a list can have, and the room of each one.
fn sizes() -> impl Iterator<Item = (usize, usize)> {
    let games = GAMES.into_iter();
    games.filter_map(|(count, kind)| Some((count, kind.game().room()?)))
}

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
    /// The mark of the account. Only the pictures have it.
    mark: usize,
    /// How long is what it says of each file.
    entry: usize,
    count: usize,
    pub(super) room: usize,
    cover: Cover,
    /// The name of the first file is hidden, so nothing that the list says of it can change.
    is_first_hidden: bool,
}

/// What a file has besides the list.
#[derive(Debug)]
enum Cover {
    Nothing,
    Picture(Key),
    Store(Store),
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

fn is_list(mark: usize, entry: usize, bytes: usize) -> bool {
    sizes().any(|(count, room)| length(mark, entry, count, room) == bytes)
}

impl Table {
    /// Whether a file that is not a picture is as long as the one of a game.
    pub(super) fn has_length(bytes: u64) -> bool {
        usize::try_from(bytes)
            .is_ok_and(|bytes| is_list(0, CONSOLE_ENTRY, bytes) || Store::has_length(bytes))
    }

    /// The same for the list of the Microsoft Store, without its MD5.
    pub(super) fn is_list_of_store(bytes: usize) -> bool {
        is_list(0, COMPUTER_ENTRY, bytes)
    }

    /// Leaves the names of the files in sight.
    pub(super) fn find(bytes: &mut Vec<u8>) -> Option<(Self, Vec<Inner>)> {
        let picture = png::find(bytes);
        let store = match picture {
            Some(_) => None,
            None => Store::open(bytes),
        };
        let (mark, entry) = match (&picture, &store) {
            (Some(_), _) => (0x10, COMPUTER_ENTRY),
            (_, Some(_)) => (0, COMPUTER_ENTRY),
            _ => (0, CONSOLE_ENTRY),
        };
        let start = if store.is_some() { SUM } else { 0 };
        let place = picture.clone().unwrap_or(start..bytes.len());
        let (count, room) =
            sizes().find(|(count, room)| length(mark, entry, *count, *room) == place.len())?;
        let list = &mut bytes[place.clone()];
        let cover = match (picture, store) {
            (Some(_), _) => {
                let key = Key::find(list)?;
                key.apply(list);
                Cover::Picture(key)
            }
            (_, Some(store)) => Cover::Store(store),
            _ => Cover::Nothing,
        };
        let mut table = Self {
            place,
            mark,
            entry,
            count,
            room,
            cover,
            is_first_hidden: false,
        };
        let files = (0..count).filter_map(|index| table.file(bytes, index));
        let mut files: Vec<_> = files.collect();
        if let Some(first) = table.hidden_file(bytes, &files) {
            table.is_first_hidden = true;
            files.insert(0, first);
        }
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

    /// The first one, when its name is there but cannot be read.
    fn hidden_file(&self, bytes: &[u8], others: &[Inner]) -> Option<Inner> {
        let entry = part(bytes, self.entry(0), self.entry)?;
        let is_seen = name(&entry[..NAME_LENGTH]).is_some();
        let is_empty = entry.iter().all(|byte| *byte == 0);
        let is_hidden = matches!(self.cover, Cover::Picture(_)) && !is_seen && !is_empty;
        is_hidden.then_some(())?;
        let name = hidden::name(entry, others.iter().map(|file| file.name.as_str()))?;
        // The game does not always say how long it is.
        let length = size_at(entry, LENGTH).filter(|length| *length > 0);
        let length = length.unwrap_or(self.room).min(self.room);
        let start = self.data(0);
        Some(Inner::whole(&name, None, start..start + length))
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
        if index == 0 && self.is_first_hidden {
            let room = &mut bytes[file.parts[0].clone()];
            room.fill(0);
            return put(room, 0, data).ok_or(EditError::TooLarge);
        }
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

    pub(super) fn finish(&self, bytes: &mut Vec<u8>) -> Result<()> {
        match &self.cover {
            Cover::Nothing => Ok(()),
            Cover::Picture(key) => {
                key.apply(&mut bytes[self.place.clone()]);
                png::check(bytes, &self.place);
                Ok(())
            }
            Cover::Store(store) => store.close(bytes),
        }
    }
}
