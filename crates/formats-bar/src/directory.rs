//! The list of files inside a BAR.

use crate::error::BarError;
use crate::stream::{check_cancel, copy};
use std::io::{Read, Seek, SeekFrom};

pub(crate) const MAGIC: &[u8; 4] = b"BAR\x01";
pub(crate) const HEADER_BYTES: u64 = 16;
pub(crate) const RECORD_BYTES: u64 = 16;
pub(crate) const MAX_ENTRIES: u64 = 65_536;
pub(crate) const MAX_CONTAINER: u64 = i32::MAX as u64;
const MAX_PAYLOAD: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: u16,
    pub name: [u8; 4],
    pub offset: u64,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    pub motionset: MotionsetType,
    pub entries: Vec<Entry>,
    pub length: u64,
}

/// How the game uses the animations of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum MotionsetType {
    Default = 0,
    Player = 1,
    Raw = 2,
}

impl TryFrom<u32> for MotionsetType {
    type Error = BarError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Default),
            1 => Ok(Self::Player),
            2 => Ok(Self::Raw),
            _ => Err(BarError::Invalid("motion-set type")),
        }
    }
}

/// How to find a file: by its position, or by its type and name.
#[derive(Debug, Clone, Copy)]
pub enum Selector {
    Position(usize),
    Named { kind: u16, name: [u8; 4] },
}

impl Directory {
    /// The position of a file. If two files have the same type and name, it is an error.
    pub fn select(&self, selector: Selector) -> Result<usize, BarError> {
        let position = match selector {
            Selector::Position(index) => (index < self.entries.len()).then_some(index),
            Selector::Named { kind, name } => self.find(kind, name)?,
        };
        position.ok_or(BarError::Selector)
    }

    pub(crate) fn find(&self, kind: u16, name: [u8; 4]) -> Result<Option<usize>, BarError> {
        let is_wanted = |entry: &Entry| entry.kind == kind && entry.name == name;
        let first = self.entries.iter().position(is_wanted);
        if self.entries.iter().rposition(is_wanted) != first {
            return Err(BarError::Selector);
        }
        Ok(first)
    }
}

/// Reads the list. `length` is the size of the whole BAR, which starts at the beginning.
pub fn read_directory(input: &mut (impl Read + Seek), length: u64) -> Result<Directory, BarError> {
    if length < HEADER_BYTES {
        return Err(BarError::Invalid("truncated header"));
    }
    if length > MAX_CONTAINER {
        return Err(BarError::Limit);
    }
    input.seek(SeekFrom::Start(0))?;
    let mut header = [0u8; 16];
    input.read_exact(&mut header)?;
    if header[..4] != *MAGIC {
        return Err(BarError::Invalid("signature"));
    }
    if header[8..12] != [0; 4] {
        return Err(BarError::Invalid("reserved header fields"));
    }
    let motionset = MotionsetType::try_from(u32::from_le_bytes(
        header[12..16].try_into().expect("fixed field"),
    ))?;
    let count = u32_at(&header, 4);
    if count > MAX_ENTRIES {
        return Err(BarError::Limit);
    }
    let directory_end = HEADER_BYTES + count * RECORD_BYTES;
    if directory_end > length {
        return Err(BarError::Invalid("truncated directory"));
    }
    let mut entries = Vec::with_capacity(count as usize);
    let mut ranges = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let mut record = [0u8; 16];
        input.read_exact(&mut record)?;
        if record[2..4] != [0; 2] {
            return Err(BarError::Invalid("linked entries"));
        }
        let offset = u32_at(&record, 8);
        let size = u32_at(&record, 12);
        if size > MAX_PAYLOAD || offset > MAX_CONTAINER {
            return Err(BarError::Limit);
        }
        if offset + size > length || (offset < directory_end && (size != 0 || offset != 0)) {
            return Err(BarError::Invalid("entry outside payload area"));
        }
        if size != 0 {
            ranges.push((offset, offset + size));
        }
        entries.push(Entry {
            kind: u16::from_le_bytes([record[0], record[1]]),
            name: record[4..8].try_into().expect("fixed field"),
            offset,
            size,
        });
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err(BarError::Invalid("overlapping entries"));
    }
    Ok(Directory {
        motionset,
        entries,
        length,
    })
}

/// Reads a file, if it is not larger than `maximum`.
pub fn read_entry_bounded(
    input: &mut (impl Read + Seek),
    length: u64,
    selector: Selector,
    maximum: usize,
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<u8>, BarError> {
    check_cancel(cancelled)?;
    let directory = read_directory(input, length)?;
    let entry = &directory.entries[directory.select(selector)?];
    if entry.size > maximum as u64 {
        return Err(BarError::Limit);
    }
    input.seek(SeekFrom::Start(entry.offset))?;
    let mut output = Vec::with_capacity(entry.size as usize);
    copy(input, &mut output, entry.size, cancelled)?;
    check_cancel(cancelled)?;
    Ok(output)
}

fn u32_at(bytes: &[u8], offset: usize) -> u64 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("fixed field")) as u64
}
