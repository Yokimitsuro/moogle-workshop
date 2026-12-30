//! A file inside a PAK, as its index describes it.

use crate::error::{Error, Result};
use crate::{MOUNT, VERSION};

const NOT_COMPRESSED: u32 = 0;
pub(crate) const ZLIB: u32 = 1;
const MAX_BLOCK: u32 = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Entry {
    /// From the folder of the game, with forward slashes: `TresGame/Content/…`.
    pub path: String,
    pub size: u64,
    pub(crate) offset: u64,
    pub(crate) stored: u64,
    pub(crate) method: u32,
    pub(crate) sha1: [u8; 20],
    /// Where each compressed part begins and ends.
    pub(crate) blocks: Vec<(u64, u64)>,
    pub(crate) block_size: u32,
    pub(crate) is_encrypted: bool,
}

impl Entry {
    /// The description is repeated before the contents.
    pub(crate) fn header_size(&self) -> u64 {
        let blocks = if self.method == NOT_COMPRESSED {
            0
        } else {
            4 + 16 * self.blocks.len() as u64
        };
        8 + 8 + 8 + 4 + 20 + blocks + 1 + 4
    }

    /// Only for files without compression nor encryption.
    pub(crate) fn write(&self, offset: u64, output: &mut Vec<u8>) {
        output.extend(offset.to_le_bytes());
        output.extend(self.stored.to_le_bytes());
        output.extend(self.size.to_le_bytes());
        output.extend(self.method.to_le_bytes());
        output.extend(self.sha1);
        output.push(0);
        output.extend(self.block_size.to_le_bytes());
    }
}

/// Reads the index from its beginning.
pub(crate) struct Fields<'a>(pub(crate) &'a [u8]);

impl Fields<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (taken, rest) = self
            .0
            .split_first_chunk()
            .ok_or(Error::Damaged("index too short"))?;
        self.0 = rest;
        Ok(*taken)
    }

    pub(crate) fn number(&mut self) -> Result<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn long(&mut self) -> Result<u64> {
        self.take().map(u64::from_le_bytes)
    }

    /// A negative length means UTF-16. The last letter is always a zero.
    pub(crate) fn text(&mut self) -> Result<String> {
        let length = self.take().map(i32::from_le_bytes)?;
        let letters = length.unsigned_abs() as usize;
        let size = if length < 0 { letters * 2 } else { letters };
        let bytes = self.0.get(..size).ok_or(Error::Damaged("name too long"))?;
        let text = if length < 0 {
            let units = bytes.as_chunks().0.iter();
            let units: Vec<u16> = units.map(|unit| u16::from_le_bytes(*unit)).collect();
            String::from_utf16(&units).ok()
        } else {
            String::from_utf8(bytes.to_vec()).ok()
        };
        self.0 = &self.0[size..];
        let text = text.ok_or(Error::Damaged("name of a file"))?;
        Ok(text.trim_end_matches('\0').to_owned())
    }

    pub(crate) fn entry(&mut self, mount: &str, version: u32) -> Result<Entry> {
        let name = self.text()?;
        let (offset, stored, size) = (self.long()?, self.long()?, self.long()?);
        let (method, sha1) = (self.number()?, self.take()?);
        let mut blocks = Vec::new();
        if method != NOT_COMPRESSED {
            for _ in 0..self.number()? {
                blocks.push((self.long()?, self.long()?));
            }
        }
        let is_encrypted = self.take::<1>()?[0] & 1 != 0;
        let block_size = self.number()?;
        if block_size > MAX_BLOCK {
            return Err(Error::Damaged("size of a block"));
        }
        // Since version 5, the blocks are counted from the entry.
        if version > VERSION {
            for block in &mut blocks {
                *block = (
                    block.0.saturating_add(offset),
                    block.1.saturating_add(offset),
                );
            }
        }
        Ok(Entry {
            path: full_path(mount, &name)?,
            size,
            offset,
            stored,
            method,
            sha1,
            blocks,
            block_size,
            is_encrypted,
        })
    }
}

/// The path of the file from the folder of the game. It never goes out of it.
fn full_path(mount: &str, name: &str) -> Result<String> {
    let mount = mount.strip_prefix(MOUNT).unwrap_or(mount);
    let path = format!("{}/{name}", mount.trim_matches('/')).replace('\\', "/");
    let path = path.trim_start_matches('/');
    let is_safe = |part: &str| {
        !part.is_empty()
            && !part.ends_with(['.', ' '])
            && !part
                .chars()
                .any(|letter| letter.is_control() || r#"<>:"|?*"#.contains(letter))
    };
    if path.split('/').all(is_safe) {
        Ok(path.to_owned())
    } else {
        Err(Error::Damaged("path of a file"))
    }
}
