//! KHMelonMix, the emulator for 358/2 Days and Re:coded.

mod release;
mod roms;
#[cfg(test)]
mod tests;

use thiserror::Error;

use crate::archive::ArchiveError;
use crate::{Access, CONTRACT_VERSION, Capability, IntegrationDescriptor, IntegrationKind};
pub use release::{WindowsPayload, decode_verified_windows_release, decode_windows_x86_64};
pub use roms::{RomDirectory, RomFile, inspect_rom_directory};

pub const VERSION: &str = "0.9.3";
pub const WINDOWS_X86_64_DOWNLOAD: &str = "https://github.com/vitor251093/KHMelonMix/releases/download/v0.9.3/MelonMix-windows-x86_64.zip";
pub const WINDOWS_X86_64_ARCHIVE_SIZE: usize = 18_015_566;
pub const WINDOWS_X86_64_ARCHIVE_SHA256: &str =
    "9e9b8c6978dbb0b1e39b3c350de012aabe597d1037306eb4d31037b861facec5";
pub const WINDOWS_X86_64_EXECUTABLE_SIZE: usize = 37_113_344;
pub const WINDOWS_X86_64_EXECUTABLE_SHA256: &str =
    "af227ab8320dd2e2f2fd51efded0c3c181eb6f71725526e40fd08937ed6b2fe5";
pub const EXECUTABLE_NAME: &str = "MelonMix.exe";
pub const COLLECTION_LAUNCHER_NAME: &str = "KINGDOM HEARTS HD 1.5+2.5 Launcher.exe";
pub const INSTALL_DIRECTORY: &str = "Image/melon";
pub const DAYS_ROM_NAME: &str = "days.nds";
pub const RECODED_ROM_NAME: &str = "recoded.nds";

pub const DESCRIPTOR: IntegrationDescriptor = IntegrationDescriptor {
    contract_version: CONTRACT_VERSION,
    id: "khmelonmix",
    name: "KHMelonMix",
    version: VERSION,
    project_url: "https://github.com/vitor251093/KHMelonMix",
    releases_url: "https://github.com/vitor251093/KHMelonMix/releases",
    kind: IntegrationKind::GameBridge,
    capabilities: &[
        Capability::Install,
        Capability::Update,
        Capability::Launch,
        Capability::OptionalAssets,
        Capability::UserSelectedContent,
    ],
    access: &[
        Access::WriteInstallation,
        Access::ReadUserSelectedFiles,
        Access::ExecuteNativeCode,
        Access::DownloadMetadata,
        Access::DownloadPayloads,
    ],
    game_ids: &["days", "recoded"],
};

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

impl From<ArchiveError> for Error {
    fn from(error: ArchiveError) -> Self {
        match error {
            ArchiveError::Invalid(message) => Self::InvalidArchive(message),
            ArchiveError::Io(error) => Self::Io(error),
        }
    }
}
