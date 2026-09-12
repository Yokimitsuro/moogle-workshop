//! Bounded inspection of Microsoft PE executable headers.

use std::io::{Read, Seek, SeekFrom};
use thiserror::Error;

const DOS_HEADER_SIZE: usize = 64;
const PE_FIXED_HEADER_SIZE: u64 = 4 + 20;
const MAX_SECTIONS: u16 = 96;
const IMAGE_FILE_EXECUTABLE_IMAGE: u16 = 0x0002;
const IMAGE_FILE_DLL: u16 = 0x2000;

/// Default maximum offset at which the PE signature may begin.
pub const DEFAULT_MAX_PE_OFFSET: u64 = 1024 * 1024;

/// Target machine declared by the COFF header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Machine {
    /// Intel 386 or compatible.
    I386,
    /// AMD64/x86-64.
    Amd64,
    /// ARM64.
    Arm64,
    /// A machine value not needed by the initial manager.
    Other(u16),
}

/// Optional-header address model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeKind {
    /// PE32 (`0x10b`).
    Pe32,
    /// PE32+ (`0x20b`).
    Pe32Plus,
}

/// Validated fields needed for installation evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeHeader {
    /// File offset of the PE signature.
    pub pe_offset: u32,
    /// COFF target machine.
    pub machine: Machine,
    /// Number of section table entries.
    pub number_of_sections: u16,
    /// COFF timestamp retained as evidence, without treating it as trustworthy time.
    pub timestamp: u32,
    /// Declared optional-header size.
    pub optional_header_size: u16,
    /// PE32 or PE32+ magic.
    pub kind: PeKind,
    /// COFF characteristic flags.
    pub characteristics: u16,
}

impl PeHeader {
    /// Whether COFF marks this file as an executable image rather than a DLL.
    #[must_use]
    pub const fn is_program(&self) -> bool {
        self.characteristics & IMAGE_FILE_EXECUTABLE_IMAGE != 0
            && self.characteristics & IMAGE_FILE_DLL == 0
    }

    /// Whether COFF marks this file as a loadable DLL image.
    #[must_use]
    pub const fn is_dll(&self) -> bool {
        self.characteristics & IMAGE_FILE_EXECUTABLE_IMAGE != 0
            && self.characteristics & IMAGE_FILE_DLL != 0
    }
}

/// Structural PE header failure.
#[derive(Debug, Error)]
pub enum PeError {
    /// Reader or seek failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// File is too short for the requested header field.
    #[error("PE file is truncated")]
    Truncated,
    /// DOS signature is not `MZ`.
    #[error("missing MZ signature")]
    InvalidDosSignature,
    /// PE header offset exceeds the configured bound.
    #[error("PE header offset {actual} exceeds maximum {maximum}")]
    PeOffsetTooLarge { actual: u64, maximum: u64 },
    /// Signature is not `PE\\0\\0`.
    #[error("missing PE signature")]
    InvalidPeSignature,
    /// Section count is outside the Windows loader range.
    #[error("PE section count {0} is outside 1..=96")]
    InvalidSectionCount(u16),
    /// Optional header is missing its magic field or extends beyond the file.
    #[error("invalid PE optional header size {0}")]
    InvalidOptionalHeaderSize(u16),
    /// Optional header magic is not PE32 or PE32+.
    #[error("unsupported PE optional header magic 0x{0:04x}")]
    UnsupportedOptionalMagic(u16),
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn synthetic_pe(machine: u16, magic: u16, sections: u16) -> Vec<u8> {
        let pe_offset = 0x80_usize;
        let optional_size = 0xf0_u16;
        let mut bytes = vec![0_u8; pe_offset + PE_FIXED_HEADER_SIZE as usize + 0xf0];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3c..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
        bytes[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
        bytes[pe_offset + 4..pe_offset + 6].copy_from_slice(&machine.to_le_bytes());
        bytes[pe_offset + 6..pe_offset + 8].copy_from_slice(&sections.to_le_bytes());
        bytes[pe_offset + 8..pe_offset + 12].copy_from_slice(&123_u32.to_le_bytes());
        bytes[pe_offset + 20..pe_offset + 22].copy_from_slice(&optional_size.to_le_bytes());
        bytes[pe_offset + 22..pe_offset + 24].copy_from_slice(&0x0022_u16.to_le_bytes());
        bytes[pe_offset + 24..pe_offset + 26].copy_from_slice(&magic.to_le_bytes());
        bytes
    }

    #[test]
    fn reads_a_synthetic_amd64_program() {
        let mut reader = Cursor::new(synthetic_pe(0x8664, 0x20b, 7));
        let header = inspect_pe(&mut reader, DEFAULT_MAX_PE_OFFSET).expect("valid fixture");
        assert_eq!(header.machine, Machine::Amd64);
        assert_eq!(header.kind, PeKind::Pe32Plus);
        assert_eq!(header.number_of_sections, 7);
        assert!(header.is_program());
        assert!(!header.is_dll());
    }

    #[test]
    fn distinguishes_a_synthetic_dll() {
        let mut bytes = synthetic_pe(0x8664, 0x20b, 7);
        bytes[0x80 + 22..0x80 + 24].copy_from_slice(&0x2022_u16.to_le_bytes());
        let header = inspect_pe(&mut Cursor::new(bytes), DEFAULT_MAX_PE_OFFSET).unwrap();
        assert!(!header.is_program());
        assert!(header.is_dll());
    }

    #[test]
    fn rejects_truncation_and_invalid_signatures() {
        assert!(matches!(
            inspect_pe(&mut Cursor::new(vec![0_u8; 10]), DEFAULT_MAX_PE_OFFSET),
            Err(PeError::Truncated)
        ));
        let mut bytes = synthetic_pe(0x8664, 0x20b, 7);
        bytes[0] = 0;
        assert!(matches!(
            inspect_pe(&mut Cursor::new(bytes), DEFAULT_MAX_PE_OFFSET),
            Err(PeError::InvalidDosSignature)
        ));
    }

    #[test]
    fn rejects_excessive_offsets_sections_and_unknown_magic() {
        let mut offset = synthetic_pe(0x8664, 0x20b, 7);
        offset[0x3c..0x40].copy_from_slice(&0x20_0000_u32.to_le_bytes());
        assert!(matches!(
            inspect_pe(&mut Cursor::new(offset), DEFAULT_MAX_PE_OFFSET),
            Err(PeError::PeOffsetTooLarge { .. })
        ));
        assert!(matches!(
            inspect_pe(
                &mut Cursor::new(synthetic_pe(0x8664, 0x20b, 97)),
                DEFAULT_MAX_PE_OFFSET
            ),
            Err(PeError::InvalidSectionCount(97))
        ));
        assert!(matches!(
            inspect_pe(
                &mut Cursor::new(synthetic_pe(0x8664, 0x9999, 7)),
                DEFAULT_MAX_PE_OFFSET
            ),
            Err(PeError::UnsupportedOptionalMagic(0x9999))
        ));
    }
}
