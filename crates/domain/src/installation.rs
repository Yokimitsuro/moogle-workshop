//! A game that was found on this computer.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Supported host operating system for installation discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostPlatform {
    /// Microsoft Windows.
    Windows,
    /// A Linux host, including Steam Deck.
    Linux,
    /// Apple macOS.
    MacOs,
    /// A future or externally supplied host identifier.
    Other(String),
}

/// Positive evidence used to identify a game installation and build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectionEvidence {
    /// Adapter-defined kind of evidence.
    pub kind: String,
    /// File or directory that supplied the evidence.
    pub path: PathBuf,
    /// Human-readable observed value or digest.
    pub observed: String,
}
