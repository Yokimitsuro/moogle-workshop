//! Checks a downloaded release and takes its files out.

use std::collections::BTreeMap;

use super::{
    COLLECTION_LAUNCHER_NAME, EXECUTABLE_NAME, Error, WINDOWS_X86_64_ARCHIVE_SHA256,
    WINDOWS_X86_64_ARCHIVE_SIZE, WINDOWS_X86_64_EXECUTABLE_SHA256, WINDOWS_X86_64_EXECUTABLE_SIZE,
};
use crate::archive::{Files, Limits, Selection, check_windows_x86_64, read_files, sha256};

pub(super) const LIMITS: Limits = Limits {
    entries: 128,
    file_bytes: 512 * 1024 * 1024,
    total_bytes: 1024 * 1024 * 1024,
};

/// The files of the version that the application knows.
const WINDOWS_FILES: [(&str, u64); 9] = [
    ("assets/DELETE_ME", 0),
    (EXECUTABLE_NAME, WINDOWS_X86_64_EXECUTABLE_SIZE as u64),
    (COLLECTION_LAUNCHER_NAME, 3_893_514),
    ("MelonMix_GameSelector.bat", 2_353),
    ("MelonMix_KHDays.bat", 168),
    ("MelonMix_KHDays.ico", 61_103),
    ("MelonMix_KHReCoded.bat", 171),
    ("MelonMix_KHReCoded.ico", 60_597),
    ("roms/DELETE_ME", 0),
];

/// All the files of a release.
#[derive(Debug)]
pub struct WindowsPayload {
    files: Files,
}

impl WindowsPayload {
    #[must_use]
    pub fn executable(&self) -> &[u8] {
        self.file(EXECUTABLE_NAME)
            .expect("a validated payload always contains MelonMix.exe")
    }

    #[must_use]
    pub fn file(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(Vec::as_slice)
    }

    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
    }
}

/// Reads the version that the application knows.
pub fn decode_windows_x86_64(archive: &[u8]) -> Result<WindowsPayload, Error> {
    if archive.len() != WINDOWS_X86_64_ARCHIVE_SIZE
        || sha256(archive) != WINDOWS_X86_64_ARCHIVE_SHA256
    {
        return Err(Error::ArchiveMismatch);
    }
    let sizes = BTreeMap::from(WINDOWS_FILES);
    let payload = payload(read_files(archive, &LIMITS, &Selection::Exactly(&sizes))?)?;
    if sha256(payload.executable()) != WINDOWS_X86_64_EXECUTABLE_SHA256 {
        return Err(Error::InvalidExecutable("digest or size mismatch".into()));
    }
    Ok(payload)
}

/// Reads a newer version. GitHub says its size and digest.
pub fn decode_verified_windows_release(
    archive: &[u8],
    expected_size: usize,
    expected_sha256: &str,
) -> Result<WindowsPayload, Error> {
    if archive.len() != expected_size || sha256(archive) != expected_sha256 {
        return Err(Error::ArchiveMismatch);
    }
    payload(read_files(archive, &LIMITS, &Selection::All)?)
}

fn payload(files: Files) -> Result<WindowsPayload, Error> {
    let executable = files
        .get(EXECUTABLE_NAME)
        .ok_or_else(|| Error::InvalidArchive("missing MelonMix.exe".into()))?;
    check_windows_x86_64(executable, |header| header.is_program())
        .map_err(Error::InvalidExecutable)?;
    if !files.contains_key(COLLECTION_LAUNCHER_NAME) {
        return Err(Error::InvalidArchive("missing collection launcher".into()));
    }
    Ok(WindowsPayload { files })
}
