//! Finds the Nintendo DS ROMs that the person already has.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::{DAYS_ROM_NAME, Error, RECODED_ROM_NAME};

const MAX_ROM_BYTES: u64 = 1024 * 1024 * 1024;
const NDS_HEADER_BYTES: usize = 0x200;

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

/// Looks for the ROMs in the folder of the person. It checks their header, but not which game
/// they are. It does not copy or change them.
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
