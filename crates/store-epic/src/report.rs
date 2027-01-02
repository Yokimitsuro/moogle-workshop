//! What was found, and what could not be read.

use moogle_domain::{DetectionEvidence, HostPlatform};
use moogle_product_catalog::KhProduct;
use std::path::PathBuf;

/// More than this is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryLimits {
    pub max_manifest_bytes: u64,
    pub max_installations: usize,
}

impl Default for DiscoveryLimits {
    fn default() -> Self {
        Self {
            max_manifest_bytes: 16 * 1024 * 1024,
            max_installations: 10_000,
        }
    }
}
/// Something that could not be read. The other games are still found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryWarning {
    pub path: PathBuf,
    pub message: String,
}
/// A collection of Epic that is installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicProductInstallation {
    pub product: &'static KhProduct,
    pub host: HostPlatform,
    pub root: PathBuf,
    pub app_version: String,
    /// The launcher starts the game with these three names.
    pub namespace_id: String,
    pub item_id: String,
    pub app_name: String,
    pub artifact_id: String,
    /// The folder of Heroic, when it installed the collection.
    pub heroic: Option<PathBuf>,
    /// How it was recognised.
    pub evidence: Vec<DetectionEvidence>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpicDiscoveryReport {
    pub searched_manifests: Vec<PathBuf>,
    /// One for each collection, at most.
    pub installations: Vec<EpicProductInstallation>,
    pub warnings: Vec<DiscoveryWarning>,
}
