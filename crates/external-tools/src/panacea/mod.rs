//! Panacea, which lets a game load files and scripts from other folders. The application
//! installs one exact version.

mod files;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use thiserror::Error;

use crate::archive::{
    ArchiveError, Files, Limits, Selection, check_windows_x86_64, read_files, sha256,
};
use crate::{Access, CONTRACT_VERSION, Capability, IntegrationDescriptor, IntegrationKind};
use files::FILES;
pub use files::{RUNTIME_DESTINATION, destinations};

pub const VERSION: &str = "release2-1691";
pub const DOWNLOAD: &str =
    "https://github.com/OpenKH/OpenKh/releases/download/release2-1691/openkh.zip";
pub const ARCHIVE_SIZE: usize = 80_524_149;
pub const ARCHIVE_SHA256: &str = "6e88976744a0fba13f605357238e88285e86ce8c092d2434b935d3feb4ac6eb2";

pub const DESCRIPTOR: IntegrationDescriptor = IntegrationDescriptor {
    contract_version: CONTRACT_VERSION,
    id: "panacea",
    name: "Panacea",
    version: VERSION,
    project_url: "https://github.com/OpenKH/OpenKh",
    releases_url: "https://github.com/OpenKH/OpenKh/releases",
    kind: IntegrationKind::ProfileRuntime,
    capabilities: &[Capability::Install, Capability::ProfileRuntime],
    access: &[Access::WriteInstallation, Access::ExecuteNativeCode],
    game_ids: &[
        "kh1-final-mix",
        "re-chain-of-memories",
        "kh2-final-mix",
        "birth-by-sleep-final-mix",
        "dream-drop-distance-hd",
    ],
};

const LIMITS: Limits = Limits {
    entries: 16_384,
    file_bytes: 32 * 1024 * 1024,
    total_bytes: 32 * 1024 * 1024,
};

#[derive(Debug, Error)]
pub enum Error {
    #[error("the downloaded Panacea archive does not match the pinned official release")]
    ArchiveMismatch,
    #[error("invalid Panacea archive: {0}")]
    InvalidArchive(String),
    #[error("invalid Panacea runtime: {0}")]
    InvalidRuntime(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<ArchiveError> for Error {
    fn from(error: ArchiveError) -> Self {
        match error {
            ArchiveError::Invalid(message) => Self::InvalidArchive(message),
            ArchiveError::Io(error) => Self::Io(error),
        }
    }
}

/// The files to install, by their path in the game folder.
#[derive(Debug)]
pub struct WindowsPayload {
    files: Files,
}

impl WindowsPayload {
    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
    }
}

/// Takes the files out of the downloaded ZIP, and checks all of them.
pub fn decode_windows_x86_64(archive: &[u8]) -> Result<WindowsPayload, Error> {
    if archive.len() != ARCHIVE_SIZE || sha256(archive) != ARCHIVE_SHA256 {
        return Err(Error::ArchiveMismatch);
    }
    let sizes = FILES.iter().map(|file| (file.source, file.size));
    let sizes = sizes.collect::<BTreeMap<_, _>>();
    let mut sources = read_files(archive, &LIMITS, &Selection::Some(&sizes))?;
    let mut files = Files::new();
    for file in &FILES {
        let bytes = sources.remove(file.source).unwrap_or_default();
        if sha256(&bytes) != file.sha256 {
            return Err(Error::InvalidArchive(format!(
                "entry '{}' does not match the pinned release",
                file.source
            )));
        }
        files.insert(file.destination.to_owned(), bytes);
    }
    check_windows_x86_64(&files[RUNTIME_DESTINATION], |header| header.is_dll())
        .map_err(Error::InvalidRuntime)?;
    Ok(WindowsPayload { files })
}
