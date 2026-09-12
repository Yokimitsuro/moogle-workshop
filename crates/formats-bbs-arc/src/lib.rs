//! Bounded Birth by Sleep ARC directory reading and copy-on-write reconstruction.
//! This crate only handles the inner `ARC` container; it does not read PSP DAT files.

use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use thiserror::Error;

const HEADER_SIZE: u64 = 16;
const RECORD_SIZE: u64 = 32;
const ALIGNMENT: u64 = 16;
const MAX_ENTRIES: usize = u16::MAX as usize;
const MAX_CONTAINER: u64 = i32::MAX as u64;
const MAX_PAYLOAD: u64 = 512 * 1024 * 1024;
const MAX_REPLACEMENTS: usize = 64 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum ArcError {
    #[error("BBS ARC I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid or unsupported BBS ARC: {0}")]
    Invalid(&'static str),
    #[error("BBS ARC resource limit exceeded")]
    Limit,
    #[error("BBS ARC entry name is missing, ambiguous, repeated or linked")]
    Selector,
    #[error("BBS ARC rebuild cancelled")]
    Cancelled,
    #[error("BBS ARC output verification failed")]
    Verification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub directory_pointer: u32,
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

impl Entry {
    pub fn is_link(&self) -> bool {
        self.directory_pointer != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    pub entries: Vec<Entry>,
    pub length: u64,
}

pub struct Replacement {
    pub name: String,
    pub bytes: Vec<u8>,
}

fn u32_at(bytes: &[u8], offset: usize) -> u64 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("fixed field")) as u64
}

fn align(value: u64) -> Result<u64, ArcError> {
    value
        .checked_add(ALIGNMENT - 1)
        .map(|value| value & !(ALIGNMENT - 1))
        .ok_or(ArcError::Limit)
}

fn parse_name(raw: &[u8; 16]) -> Result<String, ArcError> {
    let length = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
    if length == 0
        || !raw[..length].iter().all(u8::is_ascii_graphic)
        || raw[..length].contains(&b'/')
        || raw[..length].contains(&b'\\')
        || raw[length..].iter().any(|byte| *byte != 0)
    {
        return Err(ArcError::Invalid("entry name"));
    }
    String::from_utf8(raw[..length].to_vec()).map_err(|_| ArcError::Invalid("entry name"))
}

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 16
        && name.bytes().all(|byte| byte.is_ascii_graphic())
        && !name.contains(['/', '\\'])
        && !matches!(name, "." | "..")
}

fn encode_name(name: &str) -> Result<[u8; 16], ArcError> {
    if !valid_name(name) {
        return Err(ArcError::Selector);
    }
    let mut raw = [0_u8; 16];
    raw[..name.len()].copy_from_slice(name.as_bytes());
    Ok(raw)
}

/// Reads only the bounded ARC directory and validates every payload range.
pub fn read_directory(input: &mut (impl Read + Seek), length: u64) -> Result<Directory, ArcError> {
    if length < HEADER_SIZE {
        return Err(ArcError::Invalid("truncated header"));
    }
    if length > MAX_CONTAINER {
        return Err(ArcError::Limit);
    }
    input.seek(SeekFrom::Start(0))?;
    let mut header = [0_u8; 16];
    input.read_exact(&mut header)?;
    if header[..4] != *b"ARC\0" {
        return Err(ArcError::Invalid("signature"));
    }
    if u16::from_le_bytes([header[4], header[5]]) != 1 {
        return Err(ArcError::Invalid("version"));
    }
    if header[8..] != [0; 8] {
        return Err(ArcError::Invalid("reserved header fields"));
    }
    let count = u16::from_le_bytes([header[6], header[7]]) as usize;
    let directory_end = HEADER_SIZE
        .checked_add(
            (count as u64)
                .checked_mul(RECORD_SIZE)
                .ok_or(ArcError::Limit)?,
        )
        .ok_or(ArcError::Limit)?;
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
        let name = parse_name(record[16..32].try_into().expect("fixed field"))?;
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

impl Directory {
    pub fn select(&self, name: &str) -> Result<usize, ArcError> {
        if !valid_name(name) {
            return Err(ArcError::Selector);
        }
        let mut matches = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.name == name);
        let index = matches.next().ok_or(ArcError::Selector)?.0;
        if matches.next().is_some() || self.entries[index].is_link() {
            return Err(ArcError::Selector);
        }
        Ok(index)
    }
}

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
    let size = usize::try_from(entry.size).map_err(|_| ArcError::Limit)?;
    if size > maximum {
        return Err(ArcError::Limit);
    }
    input.seek(SeekFrom::Start(entry.offset))?;
    let mut output = Vec::with_capacity(size);
    copy_exact(input, &mut output, entry.size, cancelled)?;
    Ok(output)
}

fn check_cancel(cancelled: &impl Fn() -> bool) -> Result<(), ArcError> {
    if cancelled() {
        Err(ArcError::Cancelled)
    } else {
        Ok(())
    }
}

fn copy_exact(
    input: &mut impl Read,
    output: &mut impl Write,
    mut remaining: u64,
    cancelled: &impl Fn() -> bool,
) -> Result<(), ArcError> {
    let mut buffer = [0_u8; 64 * 1024];
    while remaining != 0 {
        check_cancel(cancelled)?;
        let size = remaining.min(buffer.len() as u64) as usize;
        input.read_exact(&mut buffer[..size])?;
        output.write_all(&buffer[..size])?;
        remaining -= size as u64;
    }
    check_cancel(cancelled)
}

/// Builds a new staged ARC. Existing entries retain order; new names are appended.
/// On failure, only the newly-created output is removed.
pub fn rebuild_to_new_file(
    input: &mut (impl Read + Seek),
    length: u64,
    output: &Path,
    replacements: &[Replacement],
    cancelled: &impl Fn() -> bool,
) -> Result<Directory, ArcError> {
    check_cancel(cancelled)?;
    let original = read_directory(input, length)?;
    let mut replacement_names = BTreeSet::new();
    let mut replacements_by_name = BTreeMap::new();
    let mut total = 0_usize;
    for replacement in replacements {
        if !valid_name(&replacement.name) || !replacement_names.insert(replacement.name.clone()) {
            return Err(ArcError::Selector);
        }
        total = total
            .checked_add(replacement.bytes.len())
            .ok_or(ArcError::Limit)?;
        if total > MAX_REPLACEMENTS || replacement.bytes.len() as u64 > MAX_PAYLOAD {
            return Err(ArcError::Limit);
        }
        if let Some(entry) = original
            .entries
            .iter()
            .find(|entry| entry.name == replacement.name)
            && entry.is_link()
        {
            return Err(ArcError::Selector);
        }
        replacements_by_name.insert(replacement.name.as_str(), replacement.bytes.as_slice());
    }

    let mut entries = original.entries.clone();
    for replacement in replacements {
        if !entries.iter().any(|entry| entry.name == replacement.name) {
            if entries.len() == MAX_ENTRIES {
                return Err(ArcError::Limit);
            }
            entries.push(Entry {
                directory_pointer: 0,
                name: replacement.name.clone(),
                offset: 0,
                size: replacement.bytes.len() as u64,
            });
        }
    }
    let directory_end = HEADER_SIZE
        .checked_add(
            (entries.len() as u64)
                .checked_mul(RECORD_SIZE)
                .ok_or(ArcError::Limit)?,
        )
        .ok_or(ArcError::Limit)?;
    let mut next_offset = align(directory_end)?;
    for entry in &mut entries {
        if entry.is_link() {
            entry.offset = 0;
            entry.size = 0;
            continue;
        }
        entry.offset = next_offset;
        if let Some(bytes) = replacements_by_name.get(entry.name.as_str()) {
            entry.size = bytes.len() as u64;
        }
        next_offset = align(next_offset.checked_add(entry.size).ok_or(ArcError::Limit)?)?;
        if next_offset > MAX_CONTAINER {
            return Err(ArcError::Limit);
        }
    }
    let planned = Directory {
        entries,
        length: next_offset,
    };
    check_cancel(cancelled)?;
    let mut file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(output)?;
    let result = write_and_verify(
        input,
        &original,
        &mut file,
        &planned,
        &replacements_by_name,
        cancelled,
    );
    drop(file);
    match result {
        Ok(()) => Ok(planned),
        Err(error) => {
            fs::remove_file(output)?;
            Err(error)
        }
    }
}

fn write_and_verify(
    input: &mut (impl Read + Seek),
    original: &Directory,
    output: &mut File,
    planned: &Directory,
    replacements: &BTreeMap<&str, &[u8]>,
    cancelled: &impl Fn() -> bool,
) -> Result<(), ArcError> {
    output.write_all(b"ARC\0")?;
    output.write_all(&1_u16.to_le_bytes())?;
    output.write_all(&(planned.entries.len() as u16).to_le_bytes())?;
    output.write_all(&[0; 8])?;
    for entry in &planned.entries {
        output.write_all(&entry.directory_pointer.to_le_bytes())?;
        output.write_all(&(entry.offset as u32).to_le_bytes())?;
        output.write_all(&(entry.size as u32).to_le_bytes())?;
        output.write_all(&[0; 4])?;
        output.write_all(&encode_name(&entry.name)?)?;
    }

    let original_by_name = original
        .entries
        .iter()
        .map(|entry| (entry.name.as_str(), entry))
        .collect::<BTreeMap<_, _>>();
    let mut digests = Vec::with_capacity(planned.entries.len());
    let mut buffer = [0_u8; 64 * 1024];
    for entry in &planned.entries {
        check_cancel(cancelled)?;
        if entry.is_link() {
            digests.push(None);
            continue;
        }
        let position = output.stream_position()?;
        let gap = entry
            .offset
            .checked_sub(position)
            .ok_or(ArcError::Verification)?;
        if gap >= ALIGNMENT {
            return Err(ArcError::Verification);
        }
        output.write_all(&[0_u8; ALIGNMENT as usize][..gap as usize])?;
        let mut digest = Sha256::new();
        if let Some(bytes) = replacements.get(entry.name.as_str()) {
            for chunk in bytes.chunks(buffer.len()) {
                check_cancel(cancelled)?;
                output.write_all(chunk)?;
                digest.update(chunk);
            }
        } else {
            let source = original_by_name
                .get(entry.name.as_str())
                .ok_or(ArcError::Verification)?;
            if source.is_link() || source.size != entry.size {
                return Err(ArcError::Verification);
            }
            input.seek(SeekFrom::Start(source.offset))?;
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
        digests.push(Some(digest.finalize()));
    }
    let trailing = planned
        .length
        .checked_sub(output.stream_position()?)
        .ok_or(ArcError::Verification)?;
    if trailing >= ALIGNMENT {
        return Err(ArcError::Verification);
    }
    output.write_all(&[0_u8; ALIGNMENT as usize][..trailing as usize])?;
    output.sync_all()?;
    if output.metadata()?.len() != planned.length
        || read_directory(output, planned.length)? != *planned
    {
        return Err(ArcError::Verification);
    }
    for (entry, expected) in planned.entries.iter().zip(digests) {
        let Some(expected) = expected else { continue };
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
            return Err(ArcError::Verification);
        }
    }
    check_cancel(cancelled)
}

#[cfg(test)]
mod tests;
