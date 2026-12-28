//! What was found, and what could not be read.

use moogle_domain::{DetectionEvidence, HostPlatform};
use std::path::PathBuf;

use crate::SteamProduct;

/// More than this is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryLimits {
    pub max_libraries: usize,
    pub max_library_manifest_bytes: u64,
    pub max_app_manifest_bytes: u64,
}

impl Default for DiscoveryLimits {
    fn default() -> Self {
        Self {
            max_libraries: 128,
            max_library_manifest_bytes: 4 * 1024 * 1024,
            max_app_manifest_bytes: 1024 * 1024,
        }
    }
}
/// Something that could not be read. The other games are still found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryWarning {
    pub path: PathBuf,
    pub message: String,
}
/// A collection that Steam has installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamProductInstallation {
    pub product: &'static SteamProduct,
    pub host: HostPlatform,
    pub root: PathBuf,
    pub build_id: String,
    pub state_flags: Option<String>,
    /// How it was recognised.
    pub evidence: Vec<DetectionEvidence>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SteamDiscoveryReport {
    pub searched_steamapps: Vec<PathBuf>,
    pub installations: Vec<SteamProductInstallation>,
    pub warnings: Vec<DiscoveryWarning>,
}
