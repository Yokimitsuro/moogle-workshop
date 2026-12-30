use super::*;
use crate::inspect::PE_FIXED_HEADER_SIZE;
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
