//! The list of files inside an ARC.

use crate::error::ArcError;
use crate::name::{self, valid_name};
use crate::stream::{check_cancel, copy};
use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom};

pub(crate) const MAGIC: &[u8; 4] = b"ARC\0";
pub(crate) const VERSION: u16 = 1;
pub(crate) const HEADER_BYTES: u64 = 16;
pub(crate) const RECORD_BYTES: u64 = 32;
pub(crate) const ALIGNMENT: u64 = 16;
pub(crate) const MAX_CONTAINER: u64 = i32::MAX as u64;
const MAX_PAYLOAD: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub directory_pointer: u32,
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

impl Entry {
    /// The file is in another ARC, so it has no content here.
    pub fn is_link(&self) -> bool {
        self.directory_pointer != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    pub entries: Vec<Entry>,
    pub length: u64,
}

impl Directory {
    /// The position of a file. Links cannot be read or replaced.
    pub fn select(&self, name: &str) -> Result<usize, ArcError> {
        if !valid_name(name) {
            return Err(ArcError::Selector);
        }
        let is_wanted = |entry: &Entry| entry.name == name && !entry.is_link();
        self.entries
            .iter()
            .position(is_wanted)
            .ok_or(ArcError::Selector)
    }
}

/// Reads the list. `length` is the size of the whole ARC, which starts at the beginning.
pub fn read_directory(input: &mut (impl Read + Seek), length: u64) -> Result<Directory, ArcError> {
    if length < HEADER_BYTES {
        return Err(ArcError::Invalid("truncated header"));
    }
    if length > MAX_CONTAINER {
        return Err(ArcError::Limit);
    }
    input.seek(SeekFrom::Start(0))?;
    let mut header = [0_u8; 16];
    input.read_exact(&mut header)?;
    if header[..4] != *MAGIC {
        return Err(ArcError::Invalid("signature"));
    }
    if u16::from_le_bytes([header[4], header[5]]) != VERSION {
        return Err(ArcError::Invalid("version"));
    }
    if header[8..] != [0; 8] {
        return Err(ArcError::Invalid("reserved header fields"));
    }
    let count = u16::from_le_bytes([header[6], header[7]]) as usize;
    let directory_end = HEADER_BYTES + count as u64 * RECORD_BYTES;
    if directory_end > length {
        return Err(ArcError::Invalid("truncated directory"));
    }
    let mut entries = Vec::with_capacity(count);
    let mut names = BTreeSet::new();
    let mut ranges = Vec::with_capacity(count);
    for _ in 0..count {
        let mut record = [0_u8; 32];
        input.read_exact(&mut record)?;
        let directory_pointer = u32_at(&record, 0) as u32;
        let offset = u32_at(&record, 4);
        let size = u32_at(&record, 8);
        if record[12..16] != [0; 4] {
            return Err(ArcError::Invalid("reserved entry field"));
        }
        let name = name::read(record[16..32].try_into().expect("fixed field"))?;
        if !names.insert(name.clone()) {
            return Err(ArcError::Invalid("duplicate entry name"));
        }
        if directory_pointer != 0 {
            if offset != 0 || size != 0 {
                return Err(ArcError::Invalid("linked entry payload"));
            }
        } else {
            if size > MAX_PAYLOAD || offset > MAX_CONTAINER {
                return Err(ArcError::Limit);
            }
            if offset < directory_end || !offset.is_multiple_of(ALIGNMENT) || offset + size > length
            {
                return Err(ArcError::Invalid("entry outside payload area"));
            }
            if size != 0 {
                ranges.push((offset, offset + size));
            }
        }
        entries.push(Entry {
            directory_pointer,
            name,
            offset,
            size,
        });
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err(ArcError::Invalid("overlapping entries"));
    }
    Ok(Directory { entries, length })
}

/// Reads a file, if it is not larger than `maximum`.
pub fn read_entry_bounded(
    input: &mut (impl Read + Seek),
    length: u64,
    name: &str,
    maximum: usize,
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<u8>, ArcError> {
    check_cancel(cancelled)?;
    let directory = read_directory(input, length)?;
    let entry = &directory.entries[directory.select(name)?];
    if entry.size > maximum as u64 {
        return Err(ArcError::Limit);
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
