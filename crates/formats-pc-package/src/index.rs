//! HED: where each file of a PKG is.

use crate::MAX_PACKAGE;
use crate::error::{PackageError, Result};
use crate::size::{checked_size, u32_at};
use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom, Write};

pub(crate) const MAX_ENTRIES: u64 = 65_536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub hash: [u8; 16],
    pub offset: u64,
    pub stored_size: u32,
    pub original_size: u32,
}

impl IndexEntry {
    fn read(input: &mut impl Read) -> Result<Self> {
        let mut bytes = [0; 32];
        input.read_exact(&mut bytes)?;
        Ok(Self {
            hash: bytes[..16].try_into().expect("fixed field"),
            offset: u64::from_le_bytes(bytes[16..24].try_into().expect("fixed field")),
            stored_size: u32_at(&bytes, 24),
            original_size: u32_at(&bytes, 28),
        })
    }

    pub(crate) fn end(&self) -> Result<u64> {
        self.offset
            .checked_add(u64::from(self.stored_size))
            .ok_or(PackageError::Limit)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    pub(crate) entries: Vec<IndexEntry>,
    pub(crate) package_size: u64,
}

impl Index {
    /// Reads a HED file. `package_size` is the size of its PKG.
    pub fn read(input: &mut (impl Read + Seek), package_size: u64) -> Result<Self> {
        let size = input.seek(SeekFrom::End(0))?;
        if size == 0 || size % 32 != 0 {
            return Err(PackageError::Invalid("HED length"));
        }
        if size / 32 > MAX_ENTRIES || package_size > MAX_PACKAGE {
            return Err(PackageError::Limit);
        }
        input.seek(SeekFrom::Start(0))?;
        let mut entries = Vec::with_capacity((size / 32) as usize);
        let mut hashes = BTreeSet::new();
        let mut ranges = Vec::new();
        for _ in 0..size / 32 {
            let entry = IndexEntry::read(input)?;
            let end = entry.end()?;
            if !entry.offset.is_multiple_of(16)
                || !entry.stored_size.is_multiple_of(16)
                || end > package_size
            {
                return Err(PackageError::Invalid("HED span"));
            }
            checked_size(u64::from(entry.stored_size))?;
            if entry.stored_size != 0 {
                checked_size(u64::from(entry.original_size))?;
            }
            if !hashes.insert(entry.hash) {
                return Err(PackageError::Invalid("duplicate HED hash"));
            }
            ranges.push((entry.offset, end));
            entries.push(entry);
        }
        ranges.sort_unstable();
        if ranges.windows(2).any(|p| p[0].1 > p[1].0) {
            return Err(PackageError::Invalid("overlapping HED spans"));
        }
        Ok(Self {
            entries,
            package_size,
        })
    }

    pub fn entries(&self) -> &[IndexEntry] {
        &self.entries
    }

    pub fn package_size(&self) -> u64 {
        self.package_size
    }

    pub fn find(&self, path: &str) -> Option<usize> {
        let hash = path_hash(path);
        self.entries.iter().position(|e| e.hash == hash)
    }

    pub fn write(&self, output: &mut impl Write) -> Result<()> {
        for e in &self.entries {
            output.write_all(&e.hash)?;
            output.write_all(&e.offset.to_le_bytes())?;
            output.write_all(&e.stored_size.to_le_bytes())?;
            output.write_all(&e.original_size.to_le_bytes())?;
        }
        Ok(())
    }
}

/// Files are found by the MD5 of their path. It is not used for security.
pub fn path_hash(path: &str) -> [u8; 16] {
    use md5::Digest;
    md5::Md5::digest(path.as_bytes()).into()
}
