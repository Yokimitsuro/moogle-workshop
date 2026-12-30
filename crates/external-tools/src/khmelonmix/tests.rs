use super::*;
use crate::archive::{ArchiveError, Selection, read_files, sha256};
use crate::khmelonmix::release::LIMITS;
use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

fn synthetic_nds() -> Vec<u8> {
    let mut bytes = vec![0_u8; 0x400];
    bytes[0x00..0x0c].copy_from_slice(b"SYNTHETICROM");
    bytes[0x0c..0x10].copy_from_slice(b"TEST");
    bytes[0x20..0x24].copy_from_slice(&0x200_u32.to_le_bytes());
    bytes[0x2c..0x30].copy_from_slice(&0x40_u32.to_le_bytes());
    bytes[0x30..0x34].copy_from_slice(&0x300_u32.to_le_bytes());
    bytes[0x3c..0x40].copy_from_slice(&0x40_u32.to_le_bytes());
    bytes
}

fn synthetic_pe() -> Vec<u8> {
    let pe_offset = 0x80_usize;
    let mut bytes = vec![0_u8; pe_offset + 24 + 0xf0];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
    bytes[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
    bytes[pe_offset + 4..pe_offset + 6].copy_from_slice(&0x8664_u16.to_le_bytes());
    bytes[pe_offset + 6..pe_offset + 8].copy_from_slice(&7_u16.to_le_bytes());
    bytes[pe_offset + 20..pe_offset + 22].copy_from_slice(&0xf0_u16.to_le_bytes());
    bytes[pe_offset + 22..pe_offset + 24].copy_from_slice(&0x0022_u16.to_le_bytes());
    bytes[pe_offset + 24..pe_offset + 26].copy_from_slice(&0x20b_u16.to_le_bytes());
    bytes
}

fn synthetic_app_image() -> Vec<u8> {
    let mut bytes = vec![0_u8; 64];
    bytes[..11].copy_from_slice(b"\x7fELF\x02\x01\x01\0AI\x02");
    bytes[18] = 0x3e;
    bytes
}

fn synthetic_mac_program() -> Vec<u8> {
    let mut bytes = vec![0_u8; 64];
    bytes[..8].copy_from_slice(&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 2]);
    bytes[8..12].copy_from_slice(&[1, 0, 0, 7]);
    bytes[28..32].copy_from_slice(&[1, 0, 0, 0x0c]);
    bytes
}

fn release_fixture(program: &str, bytes: &[u8]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        writer
            .start_file(program, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bytes).unwrap();
        writer
            .start_file(COLLECTION_LAUNCHER_NAME, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"launcher").unwrap();
        writer
            .start_file("assets/DELETE_ME", SimpleFileOptions::default())
            .unwrap();
        writer
            .add_directory("roms", SimpleFileOptions::default())
            .unwrap();
        writer.finish().unwrap();
    }
    cursor.into_inner()
}

#[test]
fn accepts_structurally_valid_roms_without_copying_them() {
    let temp = TempDir::new().unwrap();
    let days = temp.path().join(DAYS_ROM_NAME);
    std::fs::write(&days, synthetic_nds()).unwrap();

    let inspected = inspect_rom_directory(temp.path()).unwrap();
    assert_eq!(inspected.days.unwrap().path, days.canonicalize().unwrap());
    assert!(inspected.recoded.is_none());
}

#[test]
fn rejects_truncated_and_out_of_range_roms() {
    let temp = TempDir::new().unwrap();
    std::fs::write(temp.path().join(DAYS_ROM_NAME), [0_u8; 32]).unwrap();
    assert!(matches!(
        inspect_rom_directory(temp.path()),
        Err(Error::InvalidRom(_))
    ));

    let mut bytes = synthetic_nds();
    bytes[0x20..0x24].copy_from_slice(&0xffff_ff00_u32.to_le_bytes());
    std::fs::write(temp.path().join(DAYS_ROM_NAME), bytes).unwrap();
    assert!(matches!(
        inspect_rom_directory(temp.path()),
        Err(Error::InvalidRom(_))
    ));
}

#[test]
fn archive_decoder_rejects_unexpected_entries_before_extraction() {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        writer
            .start_file("unexpected.bin", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"payload").unwrap();
        writer.finish().unwrap();
    }
    assert!(matches!(
        read_files(
            &cursor.into_inner(),
            &LIMITS,
            &Selection::Exactly(&BTreeMap::from([(WINDOWS.program, 7)]))
        ),
        Err(ArchiveError::Invalid(_))
    ));
}

#[test]
fn verified_release_decoder_retains_bounded_official_files() {
    for (build, program) in [
        (&WINDOWS, synthetic_pe()),
        (&LINUX, synthetic_app_image()),
        (&MACOS, synthetic_mac_program()),
    ] {
        let archive = release_fixture(build.program, &program);
        let digest = sha256(&archive);
        let payload = decode(build, &archive, archive.len(), &digest).unwrap();
        assert_eq!(payload.program(), program);
        assert_eq!(
            payload.file(COLLECTION_LAUNCHER_NAME),
            Some(b"launcher".as_slice())
        );
        assert_eq!(payload.files().count(), 3);
    }
}

#[test]
fn the_program_has_to_be_for_that_system() {
    let mut only_intel = synthetic_mac_program();
    only_intel[7] = 1;
    for (build, program) in [
        (&WINDOWS, synthetic_app_image()),
        (&LINUX, synthetic_pe()),
        (&MACOS, synthetic_app_image()),
        (&MACOS, only_intel),
    ] {
        let archive = release_fixture(build.program, &program);
        assert!(matches!(
            decode(build, &archive, archive.len(), &sha256(&archive)),
            Err(Error::InvalidExecutable(_))
        ));
    }
    // The ZIP of another system.
    let archive = release_fixture(WINDOWS.program, &synthetic_pe());
    assert!(matches!(
        decode(&LINUX, &archive, archive.len(), &sha256(&archive)),
        Err(Error::InvalidArchive(_))
    ));
}

#[test]
fn verified_release_decoder_requires_exact_published_metadata() {
    let archive = release_fixture(WINDOWS.program, &synthetic_pe());
    let digest = sha256(&archive);
    assert!(matches!(
        decode(&WINDOWS, &archive, archive.len() + 1, &digest),
        Err(Error::ArchiveMismatch)
    ));
    assert!(matches!(
        decode(&WINDOWS, &archive, archive.len(), &"0".repeat(64)),
        Err(Error::ArchiveMismatch)
    ));
}
