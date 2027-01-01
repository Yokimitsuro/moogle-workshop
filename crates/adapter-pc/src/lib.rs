//! Reads and changes the PC versions of the Kingdom Hearts games.
//!
//! Changed files are built in a temporary folder; the installer puts them in the game.

mod adapter;
mod archive;
mod content;
mod error;
mod extraction;
mod games;
mod installed;
mod io;
mod known_files;
mod languages;
#[cfg(windows)]
pub mod lua;
pub mod lua_backend;
mod overlays;
mod pair;
mod parts;
mod prepare;
mod prepared;
mod progress;
mod routes;
#[cfg(test)]
mod tests;
mod videos;

pub use adapter::{OriginalAssetProvider, PcAdapter};
pub use error::Error;
pub(crate) use error::Result;
pub use extraction::{ExtractionSize, extraction_size};
pub use games::{
    BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME, edition_for_game, is_package_path,
};
pub use installed::{InstalledFiles, has_changed_packages, inspect_installed, open_installer};
pub use known_files::KnownFiles;
pub use moogle_adapter_api::{BuildEvent, Observer};
pub use pair::{DecodedAssetSummary, PairSummary};
pub use parts::PlanParts;
pub use prepared::PreparedBuild;
pub use videos::{Video, has_videos, is_video_install_path, video_path};
