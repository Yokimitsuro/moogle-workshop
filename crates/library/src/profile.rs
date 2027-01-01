//! A list of mods with its order and options.

use moogle_domain::{EditionId, GameId, ModId, ProfileId};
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
    /// Whether it has saves for itself. Otherwise it uses the ones of the player.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_saves: bool,
    /// Selected mods in user-managed order.
    pub mods: Vec<ProfileMod>,
    /// Mods that the player put in the folder of the game, by the name of their folder, and
    /// whether this profile uses them. The ones that are not here stay as they are.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub folder_mods: BTreeMap<String, bool>,
    /// The place of those mods in the list, with the same numbers as `priority`. The ones that
    /// are not here go last.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub folder_order: BTreeMap<String, i32>,
}

/// A mod in the list of a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListedMod {
    /// One of `mods`.
    Package(ModId),
    /// One that the player put in the folder of the game.
    Folder(String),
}

impl From<&ModId> for ListedMod {
    fn from(id: &ModId) -> Self {
        Self::Package(id.clone())
    }
}

impl ModProfile {
    /// All the mods with a place, from the top.
    #[must_use]
    pub fn listed_mods(&self) -> Vec<ListedMod> {
        let packages = self.mods.iter().map(|one| {
            let listed = ListedMod::from(&one.package.mod_id);
            (one.priority, listed)
        });
        let folders = self.folder_order.iter();
        let folders = folders.map(|(folder, place)| (*place, ListedMod::Folder(folder.clone())));
        let mut listed = packages.chain(folders).collect::<Vec<_>>();
        listed.sort_by_key(|(place, _)| *place);
        listed.into_iter().map(|(_, one)| one).collect()
    }

    /// Numbers the mods again in this order.
    pub(crate) fn arrange(&mut self, listed: &[ListedMod]) {
        self.folder_order.clear();
        for (place, one) in (0_i32..).zip(listed) {
            match one {
                ListedMod::Package(id) => {
                    let mut mods = self.mods.iter_mut();
                    if let Some(found) = mods.find(|one| one.package.mod_id == *id) {
                        found.priority = place;
                    }
                }
                ListedMod::Folder(folder) => {
                    self.folder_order.insert(folder.clone(), place);
                }
            }
        }
        sort_profile_mods(self);
    }
}

pub(crate) fn sort_profile_mods(profile: &mut ModProfile) {
    profile.mods.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then_with(|| left.package.cmp(&right.package))
            .then_with(|| left.variant_id.cmp(&right.variant_id))
    });
}
