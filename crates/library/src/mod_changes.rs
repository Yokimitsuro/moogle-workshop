//! Adding, updating and removing mods.

use moogle_domain::{ModId, ProfileId};
use std::collections::BTreeSet;

use crate::error::LibraryError;
use crate::library::ModLibrary;
use crate::limits::MAX_MODS_PER_PROFILE;
use crate::package::PackageKey;
use crate::profile::{MoveDirection, ProfileMod, sort_profile_mods};
use crate::validate::{check_count, find_variant, validate_variant_edition, validate_variant_game};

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
        let mod_id = package_key.mod_id.clone();
        self.assign_mod(profile_id, package_key, variant_id, 0)?;
        self.move_mod(profile_id, &mod_id, MoveDirection::Last)?;
        for (rank, selection) in self.profile_mut(profile_id)?.mods.iter_mut().enumerate() {
            selection.priority = i32::try_from(rank).expect("profile size is bounded");
        }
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
        for (rank, selection) in profile.mods.iter_mut().enumerate() {
            selection.priority = i32::try_from(rank).expect("profile size is bounded");
        }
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

    /// Enables or disables one optional operation group for an assigned mod.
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
        if !variant.options.iter().any(|option| option.id == option_id) {
            return Err(LibraryError::UnknownOption {
                variant: variant.id.clone(),
                option: option_id.to_owned(),
            });
        }
        let selection = self.selection_mut(profile_id, mod_id)?;
        if enabled {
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

    /// Moves an assigned mod by one slot or to an endpoint, preserving other mods' order.
    /// Successful moves normalize priorities without changing selections or enabled flags.
    pub fn move_mod(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
        direction: MoveDirection,
    ) -> Result<bool, LibraryError> {
        let profile = self.profile_mut(profile_id)?;
        sort_profile_mods(profile);
        let index = profile
            .mods
            .iter()
            .position(|selection| &selection.package.mod_id == mod_id)
            .ok_or_else(|| LibraryError::ModNotAssigned(mod_id.clone()))?;
        let target = match direction {
            MoveDirection::Earlier => index.checked_sub(1),
            MoveDirection::Later => (index + 1 < profile.mods.len()).then_some(index + 1),
            MoveDirection::First => (index > 0).then_some(0),
            MoveDirection::Last => {
                (index + 1 < profile.mods.len()).then_some(profile.mods.len() - 1)
            }
        };
        let Some(target) = target else {
            return Ok(false);
        };
        let selection = profile.mods.remove(index);
        profile.mods.insert(target, selection);
        for (priority, selection) in profile.mods.iter_mut().enumerate() {
            selection.priority =
                i32::try_from(priority).expect("profile mod count is bounded below the i32 range");
        }
        Ok(true)
    }
}
