//! Pinned KHMelonMix release validation and user-owned Nintendo DS ROM discovery.
//!
//! This module never downloads, installs, copies, or executes content. Callers
//! must use the transaction layer for installation and an explicit UI action
//! for launch.

use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeKind, inspect_pe};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const VERSION: &str = "0.9.3";
pub const WINDOWS_X86_64_DOWNLOAD: &str = "https://github.com/vitor251093/KHMelonMix/releases/download/v0.9.3/MelonMix-windows-x86_64.zip";
pub const WINDOWS_X86_64_ARCHIVE_SIZE: usize = 18_015_566;
pub const WINDOWS_X86_64_ARCHIVE_SHA256: &str =
    "9e9b8c6978dbb0b1e39b3c350de012aabe597d1037306eb4d31037b861facec5";
pub const WINDOWS_X86_64_EXECUTABLE_SIZE: usize = 37_113_344;
pub const WINDOWS_X86_64_EXECUTABLE_SHA256: &str =
    "af227ab8320dd2e2f2fd51efded0c3c181eb6f71725526e40fd08937ed6b2fe5";
pub const EXECUTABLE_NAME: &str = "MelonMix.exe";
pub const INSTALL_DIRECTORY: &str = "Image/melon";
pub const DAYS_ROM_NAME: &str = "days.nds";
pub const RECODED_ROM_NAME: &str = "recoded.nds";

const MAX_ROM_BYTES: u64 = 1024 * 1024 * 1024;
const NDS_HEADER_BYTES: usize = 0x200;

const WINDOWS_FILES: [(&str, u64); 9] = [
    ("assets/DELETE_ME", 0),
    (EXECUTABLE_NAME, WINDOWS_X86_64_EXECUTABLE_SIZE as u64),
    ("KINGDOM HEARTS HD 1.5+2.5 Launcher.exe", 3_893_514),
    ("MelonMix_GameSelector.bat", 2_353),
    ("MelonMix_KHDays.bat", 168),
    ("MelonMix_KHDays.ico", 61_103),
    ("MelonMix_KHReCoded.bat", 171),
    ("MelonMix_KHReCoded.ico", 60_597),
    ("roms/DELETE_ME", 0),
];

#[derive(Debug, Error)]
pub enum Error {
    #[error("the downloaded KHMelonMix archive does not match the pinned official release")]
    ArchiveMismatch,
    #[error("invalid KHMelonMix archive layout: {0}")]
    InvalidArchive(String),
    #[error("invalid KHMelonMix executable: {0}")]
    InvalidExecutable(String),
    #[error("invalid ROM directory: {0}")]
    InvalidRomDirectory(String),
    #[error("invalid Nintendo DS ROM: {0}")]
    InvalidRom(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// The only executable retained from the verified Windows archive. The
/// collection launcher and bundled shell scripts are deliberately ignored.
#[derive(Debug)]
pub struct WindowsPayload {
    executable: Vec<u8>,
}

impl WindowsPayload {
    #[must_use]
    pub fn executable(&self) -> &[u8] {
        &self.executable
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomFile {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomDirectory {
    pub path: PathBuf,
    pub days: Option<RomFile>,
    pub recoded: Option<RomFile>,
}

/// Verifies the complete pinned archive, its exact entry directory, the
/// retained executable digest, and the executable's bounded PE header.
pub fn decode_windows_x86_64(archive: &[u8]) -> Result<WindowsPayload, Error> {
    if archive.len() != WINDOWS_X86_64_ARCHIVE_SIZE
        || format!("{:x}", Sha256::digest(archive)) != WINDOWS_X86_64_ARCHIVE_SHA256
    {
        return Err(Error::ArchiveMismatch);
    }
    decode_archive(
        archive,
        &WINDOWS_FILES,
        WINDOWS_X86_64_EXECUTABLE_SHA256,
        WINDOWS_X86_64_EXECUTABLE_SIZE,
        Machine::Amd64,
    )
}

fn decode_archive(
    archive: &[u8],
    expected_files: &[(&str, u64)],
    executable_sha256: &str,
    executable_size: usize,
    machine: Machine,
) -> Result<WindowsPayload, Error> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))
        .map_err(|error| Error::InvalidArchive(error.to_string()))?;
    if zip.len() != expected_files.len() {
        return Err(Error::InvalidArchive("unexpected entry count".into()));
    }

    let expected: BTreeMap<_, _> = expected_files.iter().copied().collect();
    let mut seen = BTreeSet::new();
    let mut executable = None;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|error| Error::InvalidArchive(error.to_string()))?;
        let enclosed = entry
            .enclosed_name()
            .ok_or_else(|| Error::InvalidArchive("unsafe entry path".into()))?;
        let name = enclosed.to_string_lossy().replace('\\', "/");
        let Some(expected_size) = expected.get(name.as_str()) else {
            return Err(Error::InvalidArchive(format!("unexpected entry '{name}'")));
        };
        if !seen.insert(name.clone()) || entry.size() != *expected_size || entry.is_dir() {
            return Err(Error::InvalidArchive(format!("invalid entry '{name}'")));
        }
        if name == EXECUTABLE_NAME {
            let mut bytes = Vec::with_capacity(executable_size);
            (&mut entry)
                .take(executable_size as u64 + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() != executable_size
                || format!("{:x}", Sha256::digest(&bytes)) != executable_sha256
            {
                return Err(Error::InvalidExecutable("digest or size mismatch".into()));
            }
            let header = inspect_pe(&mut Cursor::new(&bytes), DEFAULT_MAX_PE_OFFSET)
                .map_err(|error| Error::InvalidExecutable(error.to_string()))?;
            if !header.is_program() || header.kind != PeKind::Pe32Plus || header.machine != machine
            {
                return Err(Error::InvalidExecutable(
                    "unexpected executable architecture".into(),
                ));
            }
            executable = Some(bytes);
        }
    }
    if seen.len() != expected.len() {
        return Err(Error::InvalidArchive("missing entries".into()));
    }
    Ok(WindowsPayload {
        executable: executable
            .ok_or_else(|| Error::InvalidArchive("missing MelonMix.exe".into()))?,
    })
}

/// Inspects a user-selected directory without copying or modifying its ROMs.
///
/// The checks are intentionally structural: a valid Nintendo DS header, sane
/// ARM executable ranges, and a regular file within the selected directory.
/// They do not identify or authenticate copyrighted game content.
pub fn inspect_rom_directory(path: &Path) -> Result<RomDirectory, Error> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| {
        Error::InvalidRomDirectory(format!("cannot inspect '{}': {error}", path.display()))
    })?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(Error::InvalidRomDirectory(
            "the selected path must be a regular directory".into(),
        ));
    }

    let canonical = path.canonicalize().map_err(|error| {
        Error::InvalidRomDirectory(format!("cannot resolve '{}': {error}", path.display()))
    })?;
    Ok(RomDirectory {
        days: inspect_optional_rom(&canonical, DAYS_ROM_NAME)?,
        recoded: inspect_optional_rom(&canonical, RECODED_ROM_NAME)?,
        path: canonical,
    })
}

fn inspect_optional_rom(directory: &Path, name: &str) -> Result<Option<RomFile>, Error> {
    let path = directory.join(name);
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::Io(error)),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(Error::InvalidRom(format!(
            "'{name}' must be a regular file"
        )));
    }

    if metadata.len() > MAX_ROM_BYTES {
        return Err(Error::InvalidRom(format!(
            "'{name}' exceeds the supported 1 GiB limit"
        )));
    }
    let mut file = File::open(&path)?;
    let mut header = [0_u8; NDS_HEADER_BYTES];
    file.read_exact(&mut header)
        .map_err(|_| Error::InvalidRom(format!("'{name}' has a truncated Nintendo DS header")))?;
    validate_nds_header(name, metadata.len(), &header)?;
    Ok(Some(RomFile {
        path,
        size: metadata.len(),
    }))
}

fn validate_nds_header(
    name: &str,
    file_size: u64,
    header: &[u8; NDS_HEADER_BYTES],
) -> Result<(), Error> {
    let title = &header[0x00..0x0c];
    let game_code = &header[0x0c..0x10];
    if title.iter().all(|byte| *byte == 0) || !game_code.iter().all(u8::is_ascii_alphanumeric) {
        return Err(Error::InvalidRom(format!(
            "'{name}' does not contain a plausible Nintendo DS identity header"
        )));
    }

    for (label, offset_index, size_index) in
        [("ARM9", 0x20_usize, 0x2c_usize), ("ARM7", 0x30, 0x3c)]
    {
        let offset = u32::from_le_bytes(header[offset_index..offset_index + 4].try_into().unwrap());
        let size = u32::from_le_bytes(header[size_index..size_index + 4].try_into().unwrap());
        let end = u64::from(offset)
            .checked_add(u64::from(size))
            .ok_or_else(|| {
                Error::InvalidRom(format!("'{name}' has an overflowing {label} range"))
            })?;
        if offset < NDS_HEADER_BYTES as u32 || size == 0 || end > file_size {
            return Err(Error::InvalidRom(format!(
                "'{name}' has an invalid {label} range"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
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
            decode_archive(
                &cursor.into_inner(),
                &[(EXECUTABLE_NAME, 7)],
                "00",
                7,
                Machine::Amd64
            ),
            Err(Error::InvalidArchive(_))
        ));
    }
}
