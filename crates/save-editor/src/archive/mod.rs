//! The files that keep several saves inside: the ones of a computer or a Nintendo Switch, the
//! memory cards, and the cartridges of Nintendo DS and Game Boy Advance.

mod advance;
mod card;
mod cartridge;
mod hidden;
mod numbered;
mod packed;
mod png;
mod store;
mod table;

use std::io::{self, Read};
use std::ops::Range;

use crate::bytes::put;
use crate::error::{EditError, Result};
use crate::kind::Kind;
use crate::lock::Accounts;
use advance::Advance;
use cartridge::Cartridge;
use numbered::Numbered;
use table::Table;

/// A file that is inside another one.
#[derive(Debug, Clone)]
pub(crate) struct Inner {
    pub(crate) name: String,
    /// Unix time, in seconds.
    pub(crate) modified: Option<i64>,
    /// Where its bytes are. A memory card keeps them in several pieces.
    parts: Vec<Range<usize>>,
}

impl Inner {
    fn whole(name: &str, modified: Option<i64>, place: Range<usize>) -> Self {
        Self {
            name: name.to_owned(),
            modified,
            parts: std::iter::once(place).collect(),
        }
    }
}

/// What has to be written again after a change.
#[derive(Debug)]
enum Format {
    /// The games on a computer, on Nintendo Switch and on PlayStation 4.
    Table(Table),
    Numbered(Numbered),
    Card(card::Card),
    Cartridge(Cartridge),
    Advance(Advance),
    /// A save that was taken out of a memory card.
    Packed,
    /// PlayStation 3 signs these, so they can only be read.
    Signed,
}

#[derive(Debug)]
pub(crate) struct Archive {
    bytes: Vec<u8>,
    format: Format,
    pub(crate) files: Vec<Inner>,
}

/// Why some bytes are not one of these files.
#[derive(Debug)]
pub(crate) enum NotRead {
    /// It is something else, and here it is back.
    Other(Vec<u8>),
    /// It is of an account that nobody knows.
    Locked,
}

impl Archive {
    pub(crate) fn read(
        mut bytes: Vec<u8>,
        accounts: &Accounts,
    ) -> std::result::Result<Self, NotRead> {
        let found = Table::find(&mut bytes)
            .map(|(table, files)| (Format::Table(table), files))
            .or_else(|| {
                let found = Numbered::find(&mut bytes, accounts);
                found.map(|(numbered, files)| (Format::Numbered(numbered), files))
            })
            .or_else(|| card::read(&bytes).map(|(card, files)| (Format::Card(card), files)))
            .or_else(|| {
                let found = Cartridge::find(&bytes);
                found.map(|(cartridge, files)| (Format::Cartridge(cartridge), files))
            })
            .or_else(|| {
                let found = Advance::find(&bytes);
                found.map(|(advance, files)| (Format::Advance(advance), files))
            })
            .or_else(|| packed::psu(&bytes).map(|files| (Format::Packed, files)))
            .or_else(|| packed::psv(&bytes).map(|files| (Format::Signed, files)));
        match found {
            Some((format, files)) => Ok(Self {
                bytes,
                format,
                files,
            }),
            None if numbered::is_locked(&bytes) => Err(NotRead::Locked),
            None => Err(NotRead::Other(bytes)),
        }
    }

    /// Whether a file looks like the one where a game has all its saves, from its first bytes.
    pub(crate) fn can_be_list(file: impl Read, length: u64) -> io::Result<bool> {
        let mut start = Vec::new();
        file.take(png::FIRST).read_to_end(&mut start)?;
        let is_numbered = length == numbered::LENGTH as u64;
        let is_cartridge = cartridge::can_be(&start, length) || advance::can_be(&start, length);
        let is_list = png::is_list(&start) || is_numbered || Table::has_length(length);
        Ok(is_list || is_cartridge)
    }

    pub(crate) fn is_read_only(&self) -> bool {
        matches!(self.format, Format::Signed)
    }

    /// The names of its files have the number of the slot of the game.
    pub(crate) fn has_slots(&self) -> bool {
        matches!(
            self.format,
            Format::Table(_) | Format::Numbered(_) | Format::Cartridge(_)
        )
    }

    /// Whether the file is the one of this game. Each one has a different room for its saves.
    pub(crate) fn is_of(&self, kind: Kind) -> bool {
        let room = kind.game().room();
        match &self.format {
            Format::Table(table) => room == Some(table.room),
            Format::Numbered(_) => kind == Kind::Kh02,
            Format::Cartridge(cartridge) => room == Some(cartridge.0.room),
            Format::Advance(_) => kind == Kind::Com,
            Format::Card(_) | Format::Packed | Format::Signed => false,
        }
    }

    /// The saves of a Game Boy Advance cannot go alone, so a copy of one is a copy of all.
    pub(crate) fn whole(&self) -> Option<&[u8]> {
        matches!(self.format, Format::Advance(_)).then_some(&self.bytes)
    }

    /// How the names of its files start, when the game does not give them one.
    pub(crate) fn start_of_names(&self) -> Option<&'static str> {
        match &self.format {
            Format::Cartridge(cartridge) => Some(cartridge.0.name),
            _ => None,
        }
    }

    pub(crate) fn data(&self, file: &Inner) -> Vec<u8> {
        let parts = file.parts.iter();
        let parts = parts.filter_map(|part| self.bytes.get(part.clone()));
        parts.flatten().copied().collect()
    }

    /// Changes a file that is there. Only the files of a computer can change their length.
    pub(crate) fn replace(&mut self, index: usize, data: &[u8], now: i64) -> Result<()> {
        if let Format::Table(table) = &self.format {
            return table.replace(&mut self.bytes, &mut self.files[index], data, now);
        }
        if let Format::Cartridge(cartridge) = &self.format {
            return cartridge.replace(&mut self.bytes, &self.files[index], data);
        }
        let parts = &self.files[index].parts;
        let length: usize = parts.iter().map(Range::len).sum();
        if data.len() > length {
            return Err(EditError::TooLarge);
        }
        let mut rest = data.iter().copied().chain(std::iter::repeat(0));
        for part in parts {
            self.bytes[part.clone()].fill_with(|| rest.next().unwrap_or_default());
        }
        Ok(())
    }

    /// Adds files with these names in the places that are free.
    pub(crate) fn add(&mut self, files: &[(String, Vec<u8>)], now: i64) -> Result<()> {
        let table = match &self.format {
            Format::Table(table) => table,
            Format::Numbered(_) => return self.add_numbered(files),
            Format::Cartridge(cartridge) => {
                for (name, data) in files {
                    let file = cartridge.add(&mut self.bytes, name, data)?;
                    self.files.push(file);
                }
                return Ok(());
            }
            _ => return Err(EditError::ReadOnly),
        };
        let free: Vec<_> = table.free(&self.bytes).take(files.len()).collect();
        if free.len() < files.len() {
            return Err(EditError::Full);
        }
        for ((name, data), index) in files.iter().zip(free) {
            let file = table.add(&mut self.bytes, index, name, data, now);
            self.files.push(file.ok_or(EditError::TooLarge)?);
        }
        Ok(())
    }

    /// Their place is the one that their name says.
    fn add_numbered(&mut self, files: &[(String, Vec<u8>)]) -> Result<()> {
        for (name, data) in files {
            let place = numbered::place_of(name).ok_or(EditError::Full)?;
            put(&mut self.bytes, place.start, data).ok_or(EditError::TooLarge)?;
            self.files.push(Inner::whole(name, None, place));
        }
        Ok(())
    }

    /// The whole file, with its checks right again.
    pub(crate) fn finish(mut self) -> Result<Vec<u8>> {
        match self.format {
            Format::Table(table) => table.finish(&mut self.bytes)?,
            Format::Numbered(numbered) => return Ok(numbered.finish(self.bytes)),
            Format::Card(card) => card.finish(&mut self.bytes, &self.files),
            Format::Advance(advance) => advance
                .finish(&mut self.bytes)
                .ok_or(EditError::NotEditable)?,
            Format::Cartridge(_) | Format::Packed | Format::Signed => {}
        }
        Ok(self.bytes)
    }
}
