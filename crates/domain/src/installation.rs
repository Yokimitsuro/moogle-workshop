//! A game that was found on this computer.

use semver::Version;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::ids::{EditionId, GameId, InstallationId, StoreId};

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

/// Build identity established by adapter-specific evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameBuild {
    /// A semantic version when the distribution exposes one.
    pub version: Option<Version>,
    /// Stable adapter-defined build fingerprint.
    pub fingerprint: String,
}

/// A detected installation that has not yet been modified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameInstallation {
    /// Unique local identity.
    pub id: InstallationId,
    /// Logical game identity.
    pub game: GameId,
    /// Edition or collection identity.
    pub edition: EditionId,
    /// Store, emulator, or distribution identity.
    pub store: StoreId,
    /// Host path containing the installation.
    pub root: PathBuf,
    /// Positively identified build.
    pub build: GameBuild,
    /// Evidence used to reach the detection result.
    pub evidence: Vec<DetectionEvidence>,
}
