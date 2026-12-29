//! A file of a PKG: the original one of PS2 (the base) and its high-definition files (the
//! sections).

use crate::MAX_PAYLOAD;
use crate::copy::{Control, copy_range};
use crate::decoding;
use crate::error::{PackageError, Result};
use crate::index::IndexEntry;
use crate::size::{checked_size, stored_size, u32_at};
use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom, Write};

const MAX_SECTIONS: u64 = 4096;
pub(crate) const HEADER_BYTES: u64 = 16;
pub(crate) const RECORD_BYTES: u64 = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    /// Where it is in the PKG.
    pub physical_offset: u64,
    pub stored_size: u64,
    pub decoded_size: u32,
    pub storage_code: i32,
    pub(crate) record: [u8; 48],
}

impl Section {
    /// `logical` is where it would be if nothing was compressed.
    fn read(input: &mut impl Read, physical_offset: u64, logical: u64) -> Result<Self> {
        let mut record = [0; RECORD_BYTES as usize];
        input.read_exact(&mut record)?;
        let name = section_name(&record[..32])?;
        if u64::from(u32_at(&record, 32)) != logical {
            return Err(PackageError::Invalid("noncontiguous logical offsets"));
        }
        let decoded_size = u32_at(&record, 40);
        checked_size(u64::from(decoded_size))?;
        let storage_code = u32_at(&record, 44) as i32;
        Ok(Self {
            name,
            physical_offset,
            stored_size: stored_size(storage_code, decoded_size)?,
            decoded_size,
            storage_code,
            record,
        })
    }
}

fn section_name(bytes: &[u8]) -> Result<String> {
    let end = bytes.iter().position(|byte| *byte == 0);
    let end = end.ok_or(PackageError::Invalid("unterminated section name"))?;
    let (name, padding) = bytes.split_at(end);
    // Some names have folders, such as `se/obj/se502`, or spaces.
    let is_valid = |byte: &u8| matches!(byte, b' '..=b'~') && !b"\\:".contains(byte);
    if name.is_empty() || !name.iter().all(is_valid) || padding.iter().any(|byte| *byte != 0) {
        return Err(PackageError::Invalid("section name"));
    }
    Ok(String::from_utf8_lossy(name).into_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bundle {
    pub(crate) header: [u8; 16],
    pub base_offset: u64,
    pub base_stored_size: u64,
    pub sections: Vec<Section>,
}

/// Some data of the PKG, and how it is stored.
struct Stored {
    offset: u64,
    stored_size: u64,
    decoded_size: u64,
    code: i32,
}

impl Bundle {
    /// Reads the header of a file. Its contents are not read here.
    pub fn read(input: &mut (impl Read + Seek), entry: &IndexEntry) -> Result<Self> {
        // Some entries are empty in the original packages.
        if entry.stored_size < 16 {
            return Err(PackageError::Invalid("empty indexed bundle"));
        }
        checked_size(u64::from(entry.stored_size))?;
        checked_size(u64::from(entry.original_size))?;
        let end = entry.end()?;
        if end > input.seek(SeekFrom::End(0))? {
            return Err(PackageError::Invalid("truncated bundle payload"));
        }
        input.seek(SeekFrom::Start(entry.offset))?;
        let mut header = [0; 16];
        input.read_exact(&mut header)?;
        let base_size = u32_at(&header, 0);
        if base_size != entry.original_size {
            return Err(PackageError::Invalid("base size differs from HED"));
        }
        let count = u64::from(u32_at(&header, 4));
        if count > MAX_SECTIONS {
            return Err(PackageError::Limit);
        }
        let table_size = HEADER_BYTES + count * RECORD_BYTES;
        if table_size > u64::from(entry.stored_size) {
            return Err(PackageError::Invalid("truncated descriptor table"));
        }
        let base_stored_size = stored_size(u32_at(&header, 8) as i32, base_size)?;
        let base_offset = entry.offset + table_size;
        let mut physical = base_offset + base_stored_size;
        let mut logical = table_size + u64::from(base_size);
        let mut sections = Vec::with_capacity(count as usize);
        let mut names = BTreeSet::new();
        for _ in 0..count {
            let section = Section::read(input, physical, logical)?;
            if !names.insert(section.name.to_ascii_lowercase()) {
                return Err(PackageError::Invalid("duplicate section name"));
            }
            logical += u64::from(section.decoded_size);
            checked_size(logical)?;
            physical += section.stored_size;
            if physical > end {
                return Err(PackageError::Invalid("payload outside bundle"));
            }
            sections.push(section);
        }
        if physical != end {
            return Err(PackageError::Invalid("bundle span mismatch"));
        }
        Ok(Self {
            header,
            base_offset,
            base_stored_size,
            sections,
        })
    }

    /// The size of the base once it is decoded.
    #[must_use]
    pub fn base_decoded_size(&self) -> u64 {
        u64::from(u32_at(&self.header, 0))
    }

    /// How the base is stored.
    #[must_use]
    pub fn base_storage_code(&self) -> i32 {
        u32_at(&self.header, 8) as i32
    }

    /// Copies the base, only if it is stored as it is.
    pub fn copy_plaintext_base(
        &self,
        input: &mut (impl Read + Seek),
        output: &mut impl Write,
        control: &mut Control<'_>,
    ) -> Result<[u8; 32]> {
        if self.base_storage_code() != -2 {
            return Err(PackageError::Invalid("base asset is not plaintext"));
        }
        let size = self.base_decoded_size();
        copy_range(input, output, self.base_offset, size, control)
    }

    /// Copies the base, decoded.
    pub fn copy_decoded_base(
        &self,
        input: &mut (impl Read + Seek),
        output: &mut impl Write,
        control: &mut Control<'_>,
    ) -> Result<[u8; 32]> {
        let base = Stored {
            offset: self.base_offset,
            stored_size: self.base_stored_size,
            decoded_size: self.base_decoded_size(),
            code: self.base_storage_code(),
        };
        self.copy_decoded(input, base, output, control)
    }

    /// Copies a section, decoded. Its name must be exactly the same.
    pub fn copy_decoded_section(
        &self,
        input: &mut (impl Read + Seek),
        name: &str,
        output: &mut impl Write,
        control: &mut Control<'_>,
    ) -> Result<[u8; 32]> {
        let section = self.sections.iter().find(|section| section.name == name);
        let section = section.ok_or(PackageError::Target)?;
        let section = Stored {
            offset: section.physical_offset,
            stored_size: section.stored_size,
            decoded_size: section.decoded_size.into(),
            code: section.storage_code,
        };
        self.copy_decoded(input, section, output, control)
    }

    fn copy_decoded(
        &self,
        input: &mut (impl Read + Seek),
        data: Stored,
        output: &mut impl Write,
        control: &mut Control<'_>,
    ) -> Result<[u8; 32]> {
        let Stored {
            offset,
            stored_size,
            decoded_size,
            code,
        } = data;
        if decoded_size > MAX_PAYLOAD || stored_size > MAX_PAYLOAD + 15 {
            return Err(PackageError::Limit);
        }
        let seed = &self.header;
        match code {
            -2 => copy_range(input, output, offset, decoded_size, control),
            -1 => decoding::copy_encoded(input, output, offset, decoded_size, seed, control),
            0.. => decoding::copy_encoded_zlib(
                input,
                output,
                offset,
                stored_size,
                decoded_size,
                seed,
                control,
            ),
            _ => Err(PackageError::Invalid("storage code")),
        }
    }
}
