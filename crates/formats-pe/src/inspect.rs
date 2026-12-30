use crate::error::PeError;
use crate::header::{Machine, PeHeader, PeKind};
use std::io::{Read, Seek, SeekFrom};

const DOS_HEADER_SIZE: usize = 64;
pub(crate) const PE_FIXED_HEADER_SIZE: u64 = 4 + 20;
const MAX_SECTIONS: u16 = 96;

/// Default maximum offset at which the PE signature may begin.
pub const DEFAULT_MAX_PE_OFFSET: u64 = 1024 * 1024;

/// Reads only the bounded DOS, signature, COFF, and optional-header magic fields.
pub fn inspect_pe<R: Read + Seek>(reader: &mut R, max_pe_offset: u64) -> Result<PeHeader, PeError> {
    let file_length = reader.seek(SeekFrom::End(0))?;
    if file_length < DOS_HEADER_SIZE as u64 {
        return Err(PeError::Truncated);
    }
    reader.seek(SeekFrom::Start(0))?;
    let mut dos_header = [0_u8; DOS_HEADER_SIZE];
    reader.read_exact(&mut dos_header)?;
    if &dos_header[..2] != b"MZ" {
        return Err(PeError::InvalidDosSignature);
    }
    let pe_offset = u32::from_le_bytes(
        dos_header[0x3c..0x40]
            .try_into()
            .expect("fixed DOS header range"),
    );
    if u64::from(pe_offset) > max_pe_offset {
        return Err(PeError::PeOffsetTooLarge {
            actual: u64::from(pe_offset),
            maximum: max_pe_offset,
        });
    }
    let fixed_end = u64::from(pe_offset)
        .checked_add(PE_FIXED_HEADER_SIZE)
        .ok_or(PeError::Truncated)?;
    if fixed_end > file_length {
        return Err(PeError::Truncated);
    }

    reader.seek(SeekFrom::Start(u64::from(pe_offset)))?;
    let mut fixed = [0_u8; PE_FIXED_HEADER_SIZE as usize];
    reader.read_exact(&mut fixed)?;
    if &fixed[..4] != b"PE\0\0" {
        return Err(PeError::InvalidPeSignature);
    }
    let machine_raw = u16::from_le_bytes([fixed[4], fixed[5]]);
    let number_of_sections = u16::from_le_bytes([fixed[6], fixed[7]]);
    if !(1..=MAX_SECTIONS).contains(&number_of_sections) {
        return Err(PeError::InvalidSectionCount(number_of_sections));
    }
    let timestamp = u32::from_le_bytes([fixed[8], fixed[9], fixed[10], fixed[11]]);
    let optional_header_size = u16::from_le_bytes([fixed[20], fixed[21]]);
    let characteristics = u16::from_le_bytes([fixed[22], fixed[23]]);
    if optional_header_size < 2 {
        return Err(PeError::InvalidOptionalHeaderSize(optional_header_size));
    }
    let optional_end = fixed_end
        .checked_add(u64::from(optional_header_size))
        .ok_or(PeError::Truncated)?;
    if optional_end > file_length {
        return Err(PeError::InvalidOptionalHeaderSize(optional_header_size));
    }

    let mut magic = [0_u8; 2];
    reader.read_exact(&mut magic)?;
    let magic = u16::from_le_bytes(magic);
    let kind = match magic {
        0x10b => PeKind::Pe32,
        0x20b => PeKind::Pe32Plus,
        value => return Err(PeError::UnsupportedOptionalMagic(value)),
    };
    let machine = match machine_raw {
        0x014c => Machine::I386,
        0x8664 => Machine::Amd64,
        0xaa64 => Machine::Arm64,
        value => Machine::Other(value),
    };

    Ok(PeHeader {
        pe_offset,
        machine,
        number_of_sections,
        timestamp,
        optional_header_size,
        kind,
        characteristics,
    })
}
