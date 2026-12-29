//! A list of mods with its order and options.

use moogle_domain::{EditionId, GameId, ProfileId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::package::PackageKey;

/// One mod selection inside a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileMod {
    /// Selected package release.
    pub package: PackageKey,
    /// Selected package-local variant.
    pub variant_id: String,
    /// Whether the selection participates in planning.
    pub enabled: bool,
    /// Display rank: lowest number is at the top and has highest requested precedence.
    /// The resolver translates ranks to application order while respecting dependencies.
    pub priority: i32,
    /// Optional operation groups enabled only for this profile selection.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub enabled_options: BTreeSet<String>,
}

/// Direction used to change one mod's precedence inside a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveDirection {
    /// Move one slot earlier in the profile's precedence order.
    Earlier,
    /// Move one slot later in the profile's precedence order.
    Later,
    /// Move to the first slot, preserving the relative order of all other mods.
    First,
    /// Move to the last slot, preserving the relative order of all other mods.
    Last,
}

/// A named set of mod choices for one game edition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModProfile {
    /// Stable local identity.
    pub id: ProfileId,
    /// User-facing profile name.
    pub name: String,
    /// Edition targeted by this profile.
    pub edition: EditionId,
    /// Concrete game; absent only on legacy collection-wide profiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<GameId>,
    /// Folder of the game to play with, for people who have it twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation: Option<PathBuf>,
    /// Selected mods in user-managed order.
    pub mods: Vec<ProfileMod>,
    /// Mods that the player put in the folder of the game, by the name of their folder, and
    /// whether this profile uses them. The ones that are not here stay as they are.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub folder_mods: BTreeMap<String, bool>,
}

pub(crate) fn sort_profile_mods(profile: &mut ModProfile) {
    profile.mods.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then_with(|| left.package.cmp(&right.package))
            .then_with(|| left.variant_id.cmp(&right.variant_id))
    });
}
