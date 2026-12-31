//! The sections of the manifest.

use moogle_domain::{EditionId, GameId, ModId, StoreId};
use semver::{Version, VersionReq};
use serde::Deserialize;

use super::operation::OperationSpec;

/// Top-level package manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    /// Manifest schema version.
    pub format_version: u32,
    /// Stable package identity.
    pub id: ModId,
    /// User-facing title.
    pub name: String,
    /// Semantic package version.
    pub version: Version,
    /// Display names of package authors.
    pub authors: Vec<String>,
    /// Optional package description.
    #[serde(default)]
    pub description: Option<String>,
    /// Optional SPDX license expression or user-facing license identifier.
    #[serde(default)]
    pub license: Option<String>,
    /// Other packages required by this package.
    #[serde(default)]
    pub dependencies: Vec<DependencySpec>,
    /// Packages known to be incompatible.
    #[serde(default)]
    pub conflicts: Vec<ConflictSpec>,
    /// Game-specific alternatives contained in this package.
    pub variants: Vec<VariantManifest>,
}

/// Semantic dependency on another mod.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependencySpec {
    /// Required mod identity.
    pub id: ModId,
    /// Accepted versions.
    pub requirement: VersionReq,
    /// Whether users may explicitly opt out.
    #[serde(default)]
    pub optional: bool,
    /// The page to get it from, for the players who do not have it.
    #[serde(default)]
    pub url: Option<String>,
}

/// Declared incompatibility with another mod.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConflictSpec {
    /// Conflicting mod identity.
    pub id: ModId,
    /// Conflicting versions. Defaults to all versions.
    #[serde(default = "any_version")]
    pub requirement: VersionReq,
}

fn any_version() -> VersionReq {
    VersionReq::STAR
}

/// One game, edition, store, and build alternative.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantManifest {
    /// Stable identifier local to the package.
    pub id: String,
    /// Games this variant may target.
    pub games: Vec<GameId>,
    /// Compatible editions; empty means adapter-determined.
    #[serde(default)]
    pub editions: Vec<EditionId>,
    /// Compatible stores or emulator distributions; empty means adapter-determined.
    #[serde(default)]
    pub stores: Vec<StoreId>,
    /// Exact adapter-defined build fingerprints; empty means adapter validation decides.
    #[serde(default)]
    pub builds: Vec<String>,
    /// Ordered declarative operations that are always part of the variant.
    #[serde(default)]
    pub operations: Vec<OperationSpec>,
    /// User-selectable operation groups, disabled until a profile enables them.
    #[serde(default)]
    pub optional_groups: Vec<OptionalOperationGroup>,
}

/// One independently selectable set of operations in a package variant.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionalOperationGroup {
    /// Stable identifier local to the variant.
    pub id: String,
    /// Concise user-facing label.
    pub name: String,
    /// Of the ones with the same text here, a profile enables only one or none.
    #[serde(default)]
    pub only_one_of: Option<String>,
    /// Ordered operations enabled together by the profile.
    pub operations: Vec<OperationSpec>,
}
