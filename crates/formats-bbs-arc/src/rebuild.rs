//! Writes an ARC with some files replaced or added.

use crate::directory::{
    ALIGNMENT, Directory, Entry, HEADER_BYTES, MAGIC, MAX_CONTAINER, RECORD_BYTES, VERSION,
    read_directory,
};
use crate::error::ArcError;
use crate::name::{self, valid_name};
use crate::stream::{check_cancel, copy_hashed};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAX_ENTRIES: usize = u16::MAX as usize;
/// The largest sum of the new files.
const MAX_REPLACEMENTS: usize = 64 * 1024 * 1024;

pub struct Replacement {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// The new list, and the new content of the files that change.
struct Plan<'a> {
    directory: Directory,
    contents: Vec<Option<&'a [u8]>>,
}

/// Writes the result in a new file, never over another one. If it fails, it is deleted.
/// The files keep their order, and the new ones go at the end.
pub fn rebuild_to_new_file(
    input: &mut (impl Read + Seek),
    length: u64,
    output: &Path,
    replacements: &[Replacement],
    cancelled: &impl Fn() -> bool,
) -> Result<Directory, ArcError> {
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

impl<'a> Plan<'a> {
    fn new(original: &Directory, replacements: &'a [Replacement]) -> Result<Self, ArcError> {
        let mut entries = original.entries.clone();
        let mut contents = vec![None; entries.len()];
        let mut total = 0_usize;
        for Replacement { name, bytes } in replacements {
            if !valid_name(name) {
                return Err(ArcError::Selector);
            }
            total = total.checked_add(bytes.len()).ok_or(ArcError::Limit)?;
            if total > MAX_REPLACEMENTS {
                return Err(ArcError::Limit);
            }
            let position = entries.iter().position(|entry| entry.name == *name);
            let index = position.unwrap_or_else(|| {
                entries.push(Entry {
                    directory_pointer: 0,
                    name: name.clone(),
                    offset: 0,
                    size: 0,
                });
                contents.push(None);
                entries.len() - 1
            });
            if entries[index].is_link() || contents[index].replace(bytes.as_slice()).is_some() {
                return Err(ArcError::Selector);
            }
            entries[index].size = bytes.len() as u64;
        }
        if entries.len() > MAX_ENTRIES {
            return Err(ArcError::Limit);
        }
        let mut end = HEADER_BYTES + entries.len() as u64 * RECORD_BYTES;
        for entry in entries.iter_mut().filter(|entry| !entry.is_link()) {
            entry.offset = end;
            end = (end + entry.size).next_multiple_of(ALIGNMENT);
            if end > MAX_CONTAINER {
                return Err(ArcError::Limit);
            }
        }
        Ok(Self {
            directory: Directory {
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
    ) -> Result<(), ArcError> {
        self.write_directory(output)?;
        let mut digests = Vec::with_capacity(self.contents.len());
        for (index, entry) in self.directory.entries.iter().enumerate() {
            check_cancel(cancelled)?;
            if entry.is_link() {
                continue;
            }
            digests.push(match self.contents[index] {
                Some(mut bytes) => copy_hashed(&mut bytes, output, entry.size, cancelled)?,
                None => {
                    input.seek(SeekFrom::Start(original.entries[index].offset))?;
                    copy_hashed(input, output, entry.size, cancelled)?
                }
            });
            let gap = entry.size.next_multiple_of(ALIGNMENT) - entry.size;
            output.write_all(&[0; ALIGNMENT as usize][..gap as usize])?;
        }
        output.sync_all()?;
        let length = output.metadata()?.len();
        if length != self.directory.length || read_directory(output, length)? != self.directory {
            return Err(ArcError::Verification);
        }
        let files = self.directory.entries.iter();
        for (entry, digest) in files.filter(|entry| !entry.is_link()).zip(digests) {
            output.seek(SeekFrom::Start(entry.offset))?;
            if copy_hashed(output, &mut io::sink(), entry.size, cancelled)? != digest {
                return Err(ArcError::Verification);
            }
        }
        check_cancel(cancelled)
    }

    fn write_directory(&self, output: &mut File) -> Result<(), ArcError> {
        let entries = &self.directory.entries;
        output.write_all(MAGIC)?;
        output.write_all(&VERSION.to_le_bytes())?;
        output.write_all(&(entries.len() as u16).to_le_bytes())?;
        output.write_all(&[0; 8])?;
        for entry in entries {
            output.write_all(&entry.directory_pointer.to_le_bytes())?;
            output.write_all(&(entry.offset as u32).to_le_bytes())?;
            output.write_all(&(entry.size as u32).to_le_bytes())?;
            output.write_all(&[0; 4])?;
            output.write_all(&name::write(&entry.name)?)?;
        }
        Ok(())
    }
}
