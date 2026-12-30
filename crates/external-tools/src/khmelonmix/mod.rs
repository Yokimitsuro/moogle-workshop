//! KHMelonMix, the emulator for 358/2 Days and Re:coded.

mod builds;
mod release;
mod roms;
#[cfg(test)]
mod tests;

use thiserror::Error;

use crate::archive::ArchiveError;
use crate::{Access, CONTRACT_VERSION, Capability, IntegrationDescriptor, IntegrationKind};
pub use builds::{
    Build, COLLECTION_LAUNCHER_NAME, IN_COLLECTION, IS_SUPPORTED, LINUX, MACOS, WINDOWS,
    this_system,
};
pub use release::{Payload, decode};
pub use roms::{RomDirectory, RomFile, inspect_rom_directory};

pub const VERSION: &str = "0.9.3";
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
