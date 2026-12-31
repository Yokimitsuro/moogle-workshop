//! What the library knows about each mod.

use moogle_domain::{EditionId, GameId, ModId};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Semantic identity of one immutable package release.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageKey {
    /// Stable mod identity.
    pub mod_id: ModId,
    /// Semantic package version.
    pub version: Version,
}

/// A package dependency retained for profile resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageDependency {
    /// Required mod identity.
    pub mod_id: ModId,
    /// Accepted semantic versions.
    pub requirement: VersionReq,
    /// Whether the user may explicitly opt out.
    pub optional: bool,
    /// The page to get it from, for the players who do not have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A declared package incompatibility.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageConflict {
    /// Incompatible mod identity.
    pub mod_id: ModId,
    /// Incompatible semantic versions.
    pub requirement: VersionReq,
}

/// Searchable metadata for one validated package variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageVariant {
    /// Identifier local to the package.
    pub id: String,
    /// Games declared by the package.
    pub games: Vec<GameId>,
    /// Compatible editions; empty delegates the decision to the adapter.
    pub editions: Vec<EditionId>,
    /// Number of declarative operations in the variant.
    pub operation_count: usize,
    /// User-selectable operation groups available in this variant.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<PackageOption>,
}

/// Searchable metadata for one user-selectable operation group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageOption {
    /// Stable identifier local to the package variant.
    pub id: String,
    /// Concise user-facing label.
    pub name: String,
    /// Number of operations enabled together.
    pub operation_count: usize,
    /// Of the options with the same text here, a profile has only one on, or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

impl PackageOption {
    /// Whether they cannot be on at the same time.
    pub fn excludes(&self, other: &Self) -> bool {
        self.id != other.id && self.group.is_some() && self.group == other.group
    }
}

/// Metadata for one locally available `.khmod` file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageRecord {
    /// Immutable package identity.
    pub key: PackageKey,
    /// Absolute location of the package file.
    pub path: PathBuf,
    /// User-facing mod name.
    pub name: String,
    /// User-facing author names.
    pub authors: Vec<String>,
    /// Dependencies declared by this release.
    pub dependencies: Vec<PackageDependency>,
    /// Conflicts declared by this release.
    pub conflicts: Vec<PackageConflict>,
    /// Validated alternatives contained in this package.
    pub variants: Vec<PackageVariant>,
}
