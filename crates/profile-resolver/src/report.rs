//! The order of the mods of a profile, and its problems.

use moogle_domain::{ModId, ProfileId};
use moogle_library::PackageKey;
use semver::{Version, VersionReq};
use serde::Serialize;
use std::collections::BTreeSet;

/// An enabled mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSelection {
    pub package: PackageKey,
    pub variant_id: String,
    /// The first mod has the lowest one, and the next ones write over it.
    pub priority: i32,
    pub enabled_options: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ResolutionIssue {
    /// A mod needs another one that is not in the profile.
    MissingDependency {
        source: ModId,
        dependency: ModId,
        requirement: VersionReq,
    },
    DisabledDependency {
        source: ModId,
        dependency: ModId,
    },
    IncompatibleDependencyVersion {
        source: ModId,
        dependency: ModId,
        actual: Version,
        requirement: VersionReq,
    },
    /// The author says that two mods cannot be used together.
    DeclaredConflict {
        first: ModId,
        second: ModId,
    },
    /// Some mods need each other.
    DependencyCycle {
        mods: Vec<ModId>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionReport {
    pub profile: ProfileId,
    /// Each mod is after the ones that it needs.
    pub ordered: Vec<ResolvedSelection>,
    pub issues: Vec<ResolutionIssue>,
}

impl ResolutionReport {
    /// Nothing is missing.
    #[must_use]
    pub fn can_plan(&self) -> bool {
        self.issues.is_empty()
    }
}
