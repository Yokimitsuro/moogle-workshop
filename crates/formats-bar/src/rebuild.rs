//! Writes a BAR with some files replaced or added.

use crate::directory::{
    Directory, Entry, HEADER_BYTES, MAGIC, MAX_CONTAINER, MAX_ENTRIES, MotionsetType, RECORD_BYTES,
    Selector, read_directory,
};
use crate::error::BarError;
use crate::stream::{check_cancel, copy_hashed};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// The largest sum of the new files.
const MAX_REPLACEMENTS: usize = 64 * 1024 * 1024;
const ALIGNMENT: u64 = 128;

pub struct Replacement {
    pub selector: Selector,
    pub bytes: Vec<u8>,
    /// Adds the file if there is none with that type and name.
    pub insert_if_missing: bool,
}

/// The new list, and the new content of the files that change.
struct Plan<'a> {
    directory: Directory,
    contents: Vec<Option<&'a [u8]>>,
}

/// Writes the result in a new file, never over another one. If it fails, it is deleted.
pub fn rebuild_to_new_file(
    input: &mut (impl Read + Seek),
    length: u64,
    output: &Path,
    replacements: &[Replacement],
    cancelled: &impl Fn() -> bool,
) -> Result<Directory, BarError> {
    check_cancel(cancelled)?;
    let original = read_directory(input, length)?;
    let plan = Plan::new(&original, replacements)?;
    check_cancel(cancelled)?;
    let mut file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(output)?;
    let result = plan.write_and_verify(input, &original, &mut file, cancelled);
    drop(file);
    if let Err(error) = result {
        fs::remove_file(output)?;
        return Err(error);
    }
    Ok(plan.directory)
}

/// Writes a BAR that only has these files. All of them need a name and `insert_if_missing`.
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
    let mut empty = [0; HEADER_BYTES as usize];
    empty[..4].copy_from_slice(MAGIC);
    empty[12..16].copy_from_slice(&(motionset as u32).to_le_bytes());
    rebuild_to_new_file(
        &mut Cursor::new(empty),
        HEADER_BYTES,
        output,
        entries,
        cancelled,
    )
}

impl<'a> Plan<'a> {
    fn new(original: &Directory, replacements: &'a [Replacement]) -> Result<Self, BarError> {
        let mut entries = original.entries.clone();
        let mut contents = vec![None; entries.len()];
        let mut names = BTreeSet::new();
        let mut total = 0_usize;
        for replacement in replacements {
            let bytes = replacement.bytes.as_slice();
            total = total.checked_add(bytes.len()).ok_or(BarError::Limit)?;
            if total > MAX_REPLACEMENTS {
                return Err(BarError::Limit);
            }
            let index = match replacement.selector {
                Selector::Named { kind, name } => {
                    if !names.insert((kind, name)) {
                        return Err(BarError::Selector);
                    }
                    match original.find(kind, name)? {
                        Some(index) => index,
                        None if !replacement.insert_if_missing => return Err(BarError::Selector),
                        None if entries.len() as u64 >= MAX_ENTRIES => return Err(BarError::Limit),
                        None => {
                            entries.push(Entry {
                                kind,
                                name,
                                offset: 0,
                                size: 0,
                            });
                            contents.push(None);
                            entries.len() - 1
                        }
                    }
                }
                position => original.select(position)?,
            };
            if contents[index].replace(bytes).is_some() {
                return Err(BarError::Selector);
            }
            entries[index].size = bytes.len() as u64;
        }
        let mut end = HEADER_BYTES + entries.len() as u64 * RECORD_BYTES;
        for entry in &mut entries {
            entry.offset = end.next_multiple_of(ALIGNMENT);
            end = entry.offset + entry.size;
            if end > MAX_CONTAINER {
                return Err(BarError::Limit);
            }
        }
        Ok(Self {
            directory: Directory {
                motionset: original.motionset,
                entries,
                length: end,
            },
            contents,
        })
    }

    fn write_and_verify(
        &self,
        input: &mut (impl Read + Seek),
        original: &Directory,
        output: &mut File,
        cancelled: &impl Fn() -> bool,
    ) -> Result<(), BarError> {
        self.write_directory(output)?;
        let entries = &self.directory.entries;
        let mut digests = Vec::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            check_cancel(cancelled)?;
            let gap = entry.offset - output.stream_position()?;
            output.write_all(&[0; ALIGNMENT as usize][..gap as usize])?;
            digests.push(match self.contents[index] {
                Some(mut bytes) => copy_hashed(&mut bytes, output, entry.size, cancelled)?,
                None => {
                    input.seek(SeekFrom::Start(original.entries[index].offset))?;
                    copy_hashed(input, output, entry.size, cancelled)?
                }
            });
        }
        output.sync_all()?;
        let length = output.metadata()?.len();
        if length != self.directory.length || read_directory(output, length)? != self.directory {
            return Err(BarError::Verification);
        }
        for (entry, digest) in entries.iter().zip(digests) {
            output.seek(SeekFrom::Start(entry.offset))?;
            if copy_hashed(output, &mut io::sink(), entry.size, cancelled)? != digest {
                return Err(BarError::Verification);
            }
        }
        check_cancel(cancelled)
    }

    fn write_directory(&self, output: &mut File) -> Result<(), BarError> {
        let entries = &self.directory.entries;
        output.write_all(MAGIC)?;
        output.write_all(&(entries.len() as u32).to_le_bytes())?;
        output.write_all(&[0; 4])?;
        output.write_all(&(self.directory.motionset as u32).to_le_bytes())?;
        for entry in entries {
            output.write_all(&entry.kind.to_le_bytes())?;
            output.write_all(&[0; 2])?;
            output.write_all(&entry.name)?;
            output.write_all(&(entry.offset as u32).to_le_bytes())?;
            output.write_all(&(entry.size as u32).to_le_bytes())?;
        }
        Ok(())
    }
}
