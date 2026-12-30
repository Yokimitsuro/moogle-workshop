//! Reads a PAK file.

use flate2::bufread::ZlibDecoder;
use sha1::{Digest as _, Sha1};
use std::fs::File;
use std::io::{self, Read, Seek as _, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::MAGIC;
use crate::entry::{Entry, Fields, ZLIB};
use crate::error::{Error, Result};
use crate::key::{BLOCK, Key};

const FOOTER: usize = 45;
const VERSIONS: std::ops::RangeInclusive<u32> = 3..=7;
const MAX_INDEX: u64 = 512 * 1024 * 1024;
/// A multiple of the size of a block of the encryption.
const PIECE: u64 = 1024 * 1024;

pub struct Pak {
    path: PathBuf,
    key: Option<Key>,
    entries: Vec<Entry>,
}

impl Pak {
    /// Reads the list of files. An encrypted PAK needs the key of its game.
    pub fn open(path: &Path, key: Option<&Key>) -> Result<Self> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        let footer = Footer::read(&mut file, length)?;
        let mut index = vec![0; usize::try_from(footer.size).unwrap_or(usize::MAX)];
        file.seek(SeekFrom::Start(footer.offset))?;
        file.read_exact(&mut index)?;
        if footer.is_encrypted {
            key.ok_or(Error::NeedsKey)?.decrypt(&mut index);
        }
        if Sha1::digest(&index).as_slice() != footer.sha1 {
            return Err(if footer.is_encrypted {
                Error::WrongKey
            } else {
                Error::Damaged("index")
            });
        }
        let mut fields = Fields(&index);
        let mount = fields.text()?;
        let count = fields.number()?;
        let mut entries = Vec::new();
        for _ in 0..count {
            let entry = fields.entry(&mount, footer.version)?;
            if entry.is_encrypted && key.is_none() {
                return Err(Error::NeedsKey);
            }
            let end = entry.offset.checked_add(entry.stored);
            if end.is_none_or(|end| end > length) {
                return Err(Error::Damaged("place of a file"));
            }
            entries.push(entry);
        }
        Ok(Self {
            path: path.to_owned(),
            key: key.cloned(),
            entries,
        })
    }

    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Writes the contents of a file. `progress` gets the bytes of each step, and stops the work
    /// when it returns `false`.
    pub fn read(
        &self,
        entry: &Entry,
        output: &mut dyn Write,
        progress: &mut dyn FnMut(u64) -> bool,
    ) -> Result<()> {
        let file = File::open(&self.path)?;
        let contents = Contents {
            file: &file,
            key: self.key.as_ref(),
            entry,
        };
        match entry.method {
            0 => contents.copy(output, progress),
            ZLIB => contents.inflate(output, progress),
            method => Err(Error::Unsupported(format!("compression {method}"))),
        }
    }
}

/// A file inside a PAK that is open.
struct Contents<'a> {
    file: &'a File,
    key: Option<&'a Key>,
    entry: &'a Entry,
}

impl Contents<'_> {
    fn copy(&self, output: &mut dyn Write, progress: &mut dyn FnMut(u64) -> bool) -> Result<()> {
        let entry = self.entry;
        let mut place = entry.offset + entry.header_size();
        let mut left = entry.size;
        while left > 0 {
            let size = left.min(PIECE);
            let piece = self.piece(place, size)?;
            output.write_all(&piece)?;
            place += size;
            left -= size;
            if !progress(size) {
                return Err(Error::Cancelled);
            }
        }
        Ok(())
    }

    fn inflate(&self, output: &mut dyn Write, progress: &mut dyn FnMut(u64) -> bool) -> Result<()> {
        let entry = self.entry;
        let mut left = entry.size;
        for &(start, end) in &entry.blocks {
            let size = end
                .checked_sub(start)
                .filter(|size| *size <= entry.stored)
                .ok_or(Error::Damaged("place of a block"))?;
            let piece = self.piece(start, size)?;
            let expected = left.min(u64::from(entry.block_size));
            let mut inflated = ZlibDecoder::new(piece.as_slice()).take(expected + 1);
            let written = io::copy(&mut inflated, output)?;
            if written != expected {
                return Err(Error::Damaged("size of a block"));
            }
            left -= written;
            if !progress(written) {
                return Err(Error::Cancelled);
            }
        }
        if left == 0 {
            Ok(())
        } else {
            Err(Error::Damaged("size of a file"))
        }
    }

    /// The encrypted parts are longer, to end with a whole block.
    fn piece(&self, place: u64, size: u64) -> Result<Vec<u8>> {
        let size = usize::try_from(size).map_err(|_| Error::Damaged("size of a file"))?;
        let stored = if self.entry.is_encrypted {
            size.next_multiple_of(BLOCK)
        } else {
            size
        };
        let mut file = self.file;
        file.seek(SeekFrom::Start(place))?;
        let mut bytes = vec![0; stored];
        file.read_exact(&mut bytes)?;
        if self.entry.is_encrypted {
            let key = self.key.ok_or(Error::NeedsKey)?;
            key.decrypt(&mut bytes);
        }
        bytes.truncate(size);
        Ok(bytes)
    }
}

/// The end of the file, which says where the list is.
struct Footer {
    is_encrypted: bool,
    version: u32,
    offset: u64,
    size: u64,
    sha1: [u8; 20],
}

impl Footer {
    fn read(file: &mut File, length: u64) -> Result<Self> {
        let start = length.checked_sub(FOOTER as u64);
        let start = start.ok_or(Error::Damaged("too short"))?;
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = [0; FOOTER];
        file.read_exact(&mut bytes)?;
        let number = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let long = |at: usize| u64::from(number(at)) | u64::from(number(at + 4)) << 32;
        if number(1) != MAGIC {
            return Err(Error::Unsupported("end of the file".into()));
        }
        let version = number(5);
        if !VERSIONS.contains(&version) {
            return Err(Error::Unsupported(format!("version {version}")));
        }
        let mut sha1 = [0; 20];
        sha1.copy_from_slice(&bytes[25..]);
        let footer = Self {
            // Before version 4, this byte belongs to the list.
            is_encrypted: version > 3 && bytes[0] != 0,
            version,
            offset: long(9),
            size: long(17),
            sha1,
        };
        let end = footer.offset.checked_add(footer.size);
        if footer.size > MAX_INDEX || end.is_none_or(|end| end > length) {
            return Err(Error::Damaged("place of the index"));
        }
        if footer.is_encrypted && !footer.size.is_multiple_of(BLOCK as u64) {
            return Err(Error::Damaged("size of the index"));
        }
        Ok(footer)
    }
}
