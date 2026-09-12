//! Bounded KH2 BAR directory reading and copy-on-write staged reconstruction.
//! See docs/formats/kh2-bar.md. This is NOT an installation or DLL loader API.
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;
use thiserror::Error;

const MAX_ENTRIES: u64 = 65_536;
const MAX_CONTAINER: u64 = i32::MAX as u64;
const MAX_PAYLOAD: u64 = 512 * 1024 * 1024;
const MAX_REPLACEMENTS: usize = 64 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum BarError {
    #[error("BAR I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid or unsupported BAR: {0}")]
    Invalid(&'static str),
    #[error("BAR resource limit exceeded")]
    Limit,
    #[error("BAR entry selector is missing, ambiguous or repeated")]
    Selector,
    #[error("BAR rebuild cancelled")]
    Cancelled,
    #[error("BAR output verification failed")]
    Verification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: u16,
    pub name: [u8; 4],
    pub offset: u64,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    /// Motion-set interpretation stored in the final header word.
    pub motionset: MotionsetType,
    pub entries: Vec<Entry>,
    pub length: u64,
}

/// Publicly documented interpretation of a BAR motion-set header.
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

/// Selection by directory position, or exact opaque type and four name bytes.
#[derive(Debug, Clone, Copy)]
pub enum Selector {
    Position(usize),
    Named { kind: u16, name: [u8; 4] },
}

pub struct Replacement {
    pub selector: Selector,
    pub bytes: Vec<u8>,
    /// Permit an exact named selector to append a new directory entry when no
    /// existing entry has that identity. Positional and ambiguous selectors
    /// always fail.
    pub insert_if_missing: bool,
}

fn u32_at(bytes: &[u8], offset: usize) -> u64 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("fixed field")) as u64
}

/// Reads directory metadata only. The stream must start at this BAR, with its
/// exact bounded length supplied by the enclosing package adapter.
pub fn read_directory(input: &mut (impl Read + Seek), length: u64) -> Result<Directory, BarError> {
    if length < 16 {
        return Err(BarError::Invalid("truncated header"));
    }
    if length > MAX_CONTAINER {
        return Err(BarError::Limit);
    }
    input.seek(SeekFrom::Start(0))?;
    let mut header = [0u8; 16];
    input.read_exact(&mut header)?;
    if header[..4] != *b"BAR\x01" {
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
    let directory_end = 16 + count * 16;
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

impl Directory {
    pub fn select(&self, selector: Selector) -> Result<usize, BarError> {
        match selector {
            Selector::Position(index) if index < self.entries.len() => Ok(index),
            Selector::Position(_) => Err(BarError::Selector),
            Selector::Named { kind, name } => {
                let mut matches = self
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| entry.kind == kind && entry.name == name);
                let index = matches.next().ok_or(BarError::Selector)?.0;
                if matches.next().is_some() {
                    return Err(BarError::Selector);
                }
                Ok(index)
            }
        }
    }
}

/// Reads one selected payload into memory under an explicit caller-owned cap.
///
/// This is intended only for small structured formats that must be parsed
/// before replacement. Large opaque assets continue to stream through the
/// rebuild path.
pub fn read_entry_bounded(
    input: &mut (impl Read + Seek),
    length: u64,
    selector: Selector,
    maximum: usize,
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<u8>, BarError> {
    check_cancel(cancelled)?;
    let directory = read_directory(input, length)?;
    let index = directory.select(selector)?;
    let entry = &directory.entries[index];
    let size = usize::try_from(entry.size).map_err(|_| BarError::Limit)?;
    if size > maximum {
        return Err(BarError::Limit);
    }
    input.seek(SeekFrom::Start(entry.offset))?;
    let mut output = Vec::with_capacity(size);
    let mut remaining = size;
    let mut buffer = [0_u8; 64 * 1024];
    while remaining != 0 {
        check_cancel(cancelled)?;
        let chunk = remaining.min(buffer.len());
        input.read_exact(&mut buffer[..chunk])?;
        output.extend_from_slice(&buffer[..chunk]);
        remaining -= chunk;
    }
    check_cancel(cancelled)?;
    Ok(output)
}

fn check_cancel(cancelled: &impl Fn() -> bool) -> Result<(), BarError> {
    if cancelled() {
        Err(BarError::Cancelled)
    } else {
        Ok(())
    }
}

/// Builds a NEW staged output. On error only that newly created output is
/// removed; the original input and any preexisting destination remain untouched.
/// Caller must provide a transaction-owned staging directory, not a game path.
pub fn rebuild_to_new_file(
    input: &mut (impl Read + Seek),
    length: u64,
    output: &Path,
    replacements: &[Replacement],
    cancelled: &impl Fn() -> bool,
) -> Result<Directory, BarError> {
    check_cancel(cancelled)?;
    let original = read_directory(input, length)?;
    let mut indices = BTreeSet::new();
    let mut named_selectors = BTreeSet::new();
    let mut entries = original.entries.clone();
    let mut selected = vec![None; original.entries.len()];
    let mut total = 0usize;
    for replacement in replacements {
        total = total
            .checked_add(replacement.bytes.len())
            .ok_or(BarError::Limit)?;
        if total > MAX_REPLACEMENTS {
            return Err(BarError::Limit);
        }
        let index = match replacement.selector {
            Selector::Position(index) => original.select(Selector::Position(index))?,
            Selector::Named { kind, name } => {
                if !named_selectors.insert((kind, name)) {
                    return Err(BarError::Selector);
                }
                let mut matches = original
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| entry.kind == kind && entry.name == name);
                match (matches.next(), matches.next()) {
                    (Some((index, _)), None) => index,
                    (None, None) if replacement.insert_if_missing => {
                        if entries.len() as u64 >= MAX_ENTRIES {
                            return Err(BarError::Limit);
                        }
                        let index = entries.len();
                        entries.push(Entry {
                            kind,
                            name,
                            offset: 0,
                            size: replacement.bytes.len() as u64,
                        });
                        selected.push(None);
                        index
                    }
                    _ => return Err(BarError::Selector),
                }
            }
        };
        if !indices.insert(index) {
            return Err(BarError::Selector);
        }
        selected[index] = Some(replacement.bytes.as_slice());
    }
    let mut next_offset = 16 + entries.len() as u64 * 16;
    for (index, entry) in entries.iter_mut().enumerate() {
        next_offset = next_offset.checked_add(127).ok_or(BarError::Limit)? & !127;
        entry.offset = next_offset;
        if let Some(bytes) = selected[index] {
            entry.size = bytes.len() as u64;
        }
        next_offset = next_offset.checked_add(entry.size).ok_or(BarError::Limit)?;
        if next_offset > MAX_CONTAINER {
            return Err(BarError::Limit);
        }
    }
    check_cancel(cancelled)?;
    // Never truncate an existing destination, including the original input file.
    let mut file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(output)?;
    let planned = Directory {
        motionset: original.motionset,
        entries,
        length: next_offset,
    };
    let result = write_and_verify(input, &original, &mut file, &planned, &selected, cancelled);
    drop(file);
    match result {
        Ok(()) => Ok(planned),
        Err(error) => {
            // Surface cleanup errors instead of silently leaving a partial file.
            fs::remove_file(output)?;
            Err(error)
        }
    }
}

/// Creates a new BAR in caller-owned staging from exact named entries.
///
/// This is deliberately stricter than rebuilding an existing container: every
/// replacement must explicitly permit insertion and use a named selector.
/// The destination is created atomically with respect to preexisting files and
/// removed if construction, verification, or cancellation fails.
pub fn create_to_new_file(
    output: &Path,
    motionset: MotionsetType,
    entries: &[Replacement],
    cancelled: &impl Fn() -> bool,
) -> Result<Directory, BarError> {
    if entries
        .iter()
        .any(|entry| !entry.insert_if_missing || !matches!(entry.selector, Selector::Named { .. }))
    {
        return Err(BarError::Selector);
    }
    let mut empty = [0_u8; 16];
    empty[..4].copy_from_slice(b"BAR\x01");
    empty[12..16].copy_from_slice(&(motionset as u32).to_le_bytes());
    rebuild_to_new_file(&mut Cursor::new(empty), 16, output, entries, cancelled)
}

fn write_and_verify(
    input: &mut (impl Read + Seek),
    original: &Directory,
    output: &mut File,
    planned: &Directory,
    selected: &[Option<&[u8]>],
    cancelled: &impl Fn() -> bool,
) -> Result<(), BarError> {
    output.write_all(b"BAR\x01")?;
    output.write_all(&(planned.entries.len() as u32).to_le_bytes())?;
    output.write_all(&[0; 4])?;
    output.write_all(&(planned.motionset as u32).to_le_bytes())?;
    for entry in &planned.entries {
        output.write_all(&entry.kind.to_le_bytes())?;
        output.write_all(&[0; 2])?;
        output.write_all(&entry.name)?;
        output.write_all(&(entry.offset as u32).to_le_bytes())?;
        output.write_all(&(entry.size as u32).to_le_bytes())?;
    }
    let mut digests = Vec::with_capacity(planned.entries.len());
    let mut buffer = [0; 64 * 1024];
    for (index, entry) in planned.entries.iter().enumerate() {
        check_cancel(cancelled)?;
        let position = output.stream_position()?;
        let gap = entry
            .offset
            .checked_sub(position)
            .ok_or(BarError::Verification)?;
        if gap > 127 {
            return Err(BarError::Verification);
        }
        output.write_all(&[0u8; 128][..gap as usize])?;
        let mut digest = Sha256::new();
        if let Some(bytes) = selected[index] {
            for chunk in bytes.chunks(buffer.len()) {
                check_cancel(cancelled)?;
                output.write_all(chunk)?;
                digest.update(chunk);
            }
        } else {
            input.seek(SeekFrom::Start(original.entries[index].offset))?;
            let mut remaining = entry.size;
            while remaining != 0 {
                check_cancel(cancelled)?;
                let size = remaining.min(buffer.len() as u64) as usize;
                input.read_exact(&mut buffer[..size])?;
                output.write_all(&buffer[..size])?;
                digest.update(&buffer[..size]);
                remaining -= size as u64;
            }
        }
        digests.push(digest.finalize());
    }
    output.sync_all()?;
    if output.metadata()?.len() != planned.length
        || read_directory(output, planned.length)? != *planned
    {
        return Err(BarError::Verification);
    }
    for (entry, expected) in planned.entries.iter().zip(digests) {
        output.seek(SeekFrom::Start(entry.offset))?;
        let mut remaining = entry.size;
        let mut digest = Sha256::new();
        while remaining != 0 {
            check_cancel(cancelled)?;
            let size = remaining.min(buffer.len() as u64) as usize;
            output.read_exact(&mut buffer[..size])?;
            digest.update(&buffer[..size]);
            remaining -= size as u64;
        }
        if digest.finalize() != expected {
            return Err(BarError::Verification);
        }
    }
    check_cancel(cancelled)
}

#[cfg(test)]
mod tests;
