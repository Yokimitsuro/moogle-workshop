//! Reads the files of a downloaded ZIP.

use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeHeader, PeKind, inspect_pe};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

pub(crate) type Files = BTreeMap<String, Vec<u8>>;

#[derive(Debug)]
pub(crate) enum ArchiveError {
    Invalid(String),
    Io(std::io::Error),
}

fn invalid<T>(message: impl Into<String>) -> Result<T, ArchiveError> {
    Err(ArchiveError::Invalid(message.into()))
}

pub(crate) struct Limits {
    pub(crate) entries: usize,
    pub(crate) file_bytes: u64,
    pub(crate) total_bytes: u64,
}

/// Which files of the ZIP to read. The lists have the size of each file.
pub(crate) enum Selection<'a> {
    All,
    /// The ZIP can have more files.
    Some(&'a BTreeMap<&'a str, u64>),
    /// The ZIP must have these files and no others.
    Exactly(&'a BTreeMap<&'a str, u64>),
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn read_files(
    archive: &[u8],
    limits: &Limits,
    selection: &Selection<'_>,
) -> Result<Files, ArchiveError> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))
        .map_err(|error| ArchiveError::Invalid(error.to_string()))?;
    if zip.is_empty() || zip.len() > limits.entries {
        return invalid("unsupported entry count");
    }
    let mut files = Files::new();
    let mut total = 0_u64;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|error| ArchiveError::Invalid(error.to_string()))?;
        let Some(path) = entry.enclosed_name() else {
            return invalid("unsafe entry path");
        };
        let name = path.to_string_lossy().replace('\\', "/");
        let size = entry.size();
        let expected = match selection {
            _ if entry.is_dir() => continue,
            Selection::All => size,
            Selection::Some(sizes) => match sizes.get(name.as_str()) {
                Some(size) => *size,
                None => continue,
            },
            Selection::Exactly(sizes) => match sizes.get(name.as_str()) {
                Some(size) => *size,
                None => return invalid(format!("unexpected entry '{name}'")),
            },
        };
        if name.is_empty() || size != expected || size > limits.file_bytes {
            return invalid(format!("invalid entry '{name}'"));
        }
        total = total.saturating_add(size);
        if total > limits.total_bytes {
            return invalid("the files are too large");
        }
        if files.contains_key(&name) {
            return invalid(format!("duplicate entry '{name}'"));
        }
        let mut bytes = Vec::with_capacity(size.try_into().unwrap_or(0));
        // The size in the ZIP can be false.
        (&mut entry)
            .take(size.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(ArchiveError::Io)?;
        if bytes.len() as u64 != size {
            return invalid(format!("truncated entry '{name}'"));
        }
        files.insert(name, bytes);
    }
    if let Selection::Some(sizes) | Selection::Exactly(sizes) = selection
        && files.len() != sizes.len()
    {
        return invalid("one or more required files are missing");
    }
    Ok(files)
}

/// Checks that a program or DLL is for 64-bit Windows.
pub(crate) fn check_windows_x86_64(
    bytes: &[u8],
    is_expected: impl Fn(&PeHeader) -> bool,
) -> Result<(), String> {
    let header = inspect_pe(&mut Cursor::new(bytes), DEFAULT_MAX_PE_OFFSET)
        .map_err(|error| error.to_string())?;
    if header.machine != Machine::Amd64 || header.kind != PeKind::Pe32Plus || !is_expected(&header)
    {
        return Err("unexpected executable architecture".into());
    }
    Ok(())
}

/// Checks that a program is an AppImage for 64-bit Linux.
pub(crate) fn check_linux_app_image(bytes: &[u8]) -> Result<(), String> {
    const PROGRAM_64_BIT: &[u8] = b"\x7fELF\x02\x01";
    const APP_IMAGE: &[u8] = b"AI\x02";
    const X86_64: &[u8] = &[0x3e, 0];
    let is_expected = bytes.starts_with(PROGRAM_64_BIT)
        && bytes.get(8..11) == Some(APP_IMAGE)
        && bytes.get(18..20) == Some(X86_64);
    is_expected
        .then_some(())
        .ok_or_else(|| "unexpected executable architecture".into())
}

/// Checks that a program is for the two processors that a Mac can have.
pub(crate) fn check_mac_program(bytes: &[u8]) -> Result<(), String> {
    const SEVERAL_PROCESSORS: &[u8] = &[0xca, 0xfe, 0xba, 0xbe];
    const X86_64: &[u8] = &[1, 0, 0, 7];
    const ARM_64: &[u8] = &[1, 0, 0, 0x0c];
    /// How many bytes describe each processor.
    const ENTRY: usize = 20;
    let count = bytes.get(4..8).map_or(0, |count| usize::from(count[3]));
    let entries = bytes.get(8..8 + count * ENTRY).unwrap_or_default();
    let has = |processor: &[u8]| entries.chunks(ENTRY).any(|one| one.starts_with(processor));
    (bytes.starts_with(SEVERAL_PROCESSORS) && has(X86_64) && has(ARM_64))
        .then_some(())
        .ok_or_else(|| "unexpected executable architecture".into())
}
