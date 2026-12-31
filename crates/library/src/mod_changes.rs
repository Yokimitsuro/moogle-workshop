//! Adding, updating and removing mods.

use moogle_domain::{ModId, ProfileId};
use std::collections::BTreeSet;

use crate::error::LibraryError;
use crate::library::ModLibrary;
use crate::limits::MAX_MODS_PER_PROFILE;
use crate::package::PackageKey;
use crate::profile::{ListedMod, MoveDirection, ProfileMod, sort_profile_mods};
use crate::validate::{
    check_count, find_variant, validate_folder_mods, validate_variant_edition,
    validate_variant_game,
};

impl ModLibrary {
    /// Adds one disabled-by-default package selection to a profile.
    pub fn assign_mod(
        &mut self,
        profile_id: ProfileId,
        package_key: PackageKey,
        variant_id: impl Into<String>,
        priority: i32,
    ) -> Result<(), LibraryError> {
        let variant_id = variant_id.into();
        let package = self.package(&package_key)?;
        let edition = self.profile(profile_id)?.edition.clone();
        let variant = find_variant(package, &variant_id)?;
        validate_variant_edition(variant, &edition)?;
        validate_variant_game(variant, self.profile(profile_id)?.game.as_ref())?;
        if self
            .profile(profile_id)?
            .mods
            .iter()
            .any(|selection| selection.package.mod_id == package_key.mod_id)
        {
            return Err(LibraryError::ModAlreadyAssigned(package_key.mod_id));
        }

        let profile = self.profile_mut(profile_id)?;
        check_count("profile mods", profile.mods.len() + 1, MAX_MODS_PER_PROFILE)?;
        profile.mods.push(ProfileMod {
            package: package_key,
            variant_id,
            enabled: false,
            priority,
            enabled_options: BTreeSet::new(),
        });
        sort_profile_mods(profile);
        Ok(())
    }

    /// Adds a disabled selection at the bottom, even when old ranks are sparse or maximal.
    pub fn append_mod(
        &mut self,
        profile_id: ProfileId,
        package_key: PackageKey,
        variant_id: impl Into<String>,
    ) -> Result<(), LibraryError> {
        let added = ListedMod::from(&package_key.mod_id);
        let mut listed = self.profile(profile_id)?.listed_mods();
        self.assign_mod(profile_id, package_key, variant_id, 0)?;
        listed.push(added);
        self.profile_mut(profile_id)?.arrange(&listed);
        Ok(())
    }

    /// Detaches a mod from one profile only, preserving its package and other profiles.
    pub fn unassign_mod(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
    ) -> Result<(), LibraryError> {
        let profile = self.profile_mut(profile_id)?;
        let index = profile
            .mods
            .iter()
            .position(|selection| &selection.package.mod_id == mod_id)
            .ok_or_else(|| LibraryError::ModNotAssigned(mod_id.clone()))?;
        profile.mods.remove(index);
        profile.arrange(&profile.listed_mods());
        Ok(())
    }

    /// Enables or disables one assigned mod.
    pub fn set_mod_enabled(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
        enabled: bool,
    ) -> Result<(), LibraryError> {
        let selection = self.selection_mut(profile_id, mod_id)?;
        selection.enabled = enabled;
        Ok(())
    }

    /// Enables or disables one optional operation group for an assigned mod. The others of its
    /// group are turned off when it is enabled.
    pub fn set_mod_option_enabled(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
        option_id: &str,
        enabled: bool,
    ) -> Result<(), LibraryError> {
        let selection = self
            .profile(profile_id)?
            .mods
            .iter()
            .find(|selection| &selection.package.mod_id == mod_id)
            .ok_or_else(|| LibraryError::ModNotAssigned(mod_id.clone()))?;
        let package = self.package(&selection.package)?;
        let variant = find_variant(package, &selection.variant_id)?;
        let options = &variant.options;
        let Some(option) = options.iter().find(|option| option.id == option_id) else {
            return Err(LibraryError::UnknownOption {
                variant: variant.id.clone(),
                option: option_id.to_owned(),
            });
        };
        let others = options.iter().filter(|other| option.excludes(other));
        let others: Vec<_> = others.map(|other| other.id.clone()).collect();
        let selection = self.selection_mut(profile_id, mod_id)?;
        if enabled {
            for other in &others {
                selection.enabled_options.remove(other);
            }
            selection.enabled_options.insert(option_id.to_owned());
        } else {
            selection.enabled_options.remove(option_id);
        }
        Ok(())
    }

    /// Changes mod precedence and restores deterministic ordering.
    pub fn set_mod_priority(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
        priority: i32,
    ) -> Result<(), LibraryError> {
        let profile = self.profile_mut(profile_id)?;
        let selection = profile
            .mods
            .iter_mut()
            .find(|selection| &selection.package.mod_id == mod_id)
            .ok_or_else(|| LibraryError::ModNotAssigned(mod_id.clone()))?;
        selection.priority = priority;
        sort_profile_mods(profile);
        Ok(())
    }

    /// Moves a mod by one slot or to an endpoint, preserving the order of the others.
    /// `folders` are the mods of the folder of the game, in the order that the player sees.
    /// Successful moves number the whole list again.
    pub fn move_mod(
        &mut self,
        profile_id: ProfileId,
        moved: impl Into<ListedMod>,
        direction: MoveDirection,
        folders: &[String],
    ) -> Result<bool, LibraryError> {
        validate_folder_mods(folders.iter())?;
        let profile = self.profile_mut(profile_id)?;
        let mut listed = profile.listed_mods();
        // The ones that are not in the folder now would be steps that nobody sees.
        listed.retain(|one| match one {
            ListedMod::Package(_) => true,
            ListedMod::Folder(folder) => folders.contains(folder),
        });
        for folder in folders {
            let folder = ListedMod::Folder(folder.clone());
            if !listed.contains(&folder) {
                listed.push(folder);
            }
        }
        let moved = moved.into();
        let index = listed.iter().position(|one| *one == moved);
        let index = index.ok_or_else(|| match &moved {
            ListedMod::Package(id) => LibraryError::ModNotAssigned(id.clone()),
            ListedMod::Folder(_) => LibraryError::InvalidDisplayText {
                field: "folder mod",
            },
        })?;
        let last = listed.len() - 1;
        let target = match direction {
            MoveDirection::Earlier => index.saturating_sub(1),
            MoveDirection::Later => last.min(index + 1),
            MoveDirection::First => 0,
            MoveDirection::Last => last,
        };
        if target == index {
            return Ok(false);
        }
        let moved = listed.remove(index);
        listed.insert(target, moved);
        profile.arrange(&listed);
        Ok(true)
    }
}
