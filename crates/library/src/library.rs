//! The mods and profiles that the user has.

use moogle_domain::{ModId, ProfileId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::error::LibraryError;
use crate::limits::{LIBRARY_SCHEMA_VERSION, MAX_MODS_PER_PROFILE, MAX_PACKAGES, MAX_PROFILES};
use crate::package::{PackageKey, PackageRecord};
use crate::profile::{ModProfile, ProfileMod};
use crate::validate::{
    check_count, duplicate, package_key_text, validate_folder_mods, validate_installation,
    validate_package, validate_selection, validate_text,
};

/// Complete serializable state of the local library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModLibrary {
    /// Schema used to serialize this state.
    pub schema_version: u32,
    /// Locally imported package releases.
    pub packages: Vec<PackageRecord>,
    /// User-created profiles.
    pub profiles: Vec<ModProfile>,
    /// Profile currently selected in the UI.
    pub active_profile: Option<ProfileId>,
}

impl Default for ModLibrary {
    fn default() -> Self {
        Self {
            schema_version: LIBRARY_SCHEMA_VERSION,
            packages: Vec::new(),
            profiles: Vec::new(),
            active_profile: None,
        }
    }
}

impl ModLibrary {
    /// Validates state after deserialization or before persistence.
    pub fn validate(&self) -> Result<(), LibraryError> {
        if self.schema_version != LIBRARY_SCHEMA_VERSION {
            return Err(LibraryError::UnsupportedSchema(self.schema_version));
        }
        check_count("packages", self.packages.len(), MAX_PACKAGES)?;
        check_count("profiles", self.profiles.len(), MAX_PROFILES)?;

        let mut package_keys = BTreeSet::new();
        for package in &self.packages {
            validate_package(package)?;
            if !package_keys.insert(package.key.clone()) {
                return Err(duplicate("package", package_key_text(&package.key)));
            }
        }

        let mut profile_ids = BTreeSet::new();
        for profile in &self.profiles {
            validate_text("profile name", &profile.name)?;
            validate_installation(profile.installation.as_deref())?;
            validate_folder_mods(profile.folder_mods.keys())?;
            validate_folder_mods(profile.folder_order.keys())?;
            check_count("profile mods", profile.mods.len(), MAX_MODS_PER_PROFILE)?;
            if !profile_ids.insert(profile.id) {
                return Err(duplicate("profile", profile.id.to_string()));
            }

            let mut selected_mods = BTreeSet::new();
            for selection in &profile.mods {
                if !selected_mods.insert(selection.package.mod_id.clone()) {
                    return Err(LibraryError::ModAlreadyAssigned(
                        selection.package.mod_id.clone(),
                    ));
                }
                let package = self.package(&selection.package)?;
                validate_selection(profile, selection, package)?;
            }
        }

        if let Some(active_profile) = self.active_profile
            && !profile_ids.contains(&active_profile)
        {
            return Err(LibraryError::UnknownProfile(active_profile));
        }
        Ok(())
    }

    /// The name of a mod for the user, or its id if it is not here any more.
    #[must_use]
    pub fn mod_name<'a>(&'a self, id: &'a ModId) -> &'a str {
        let mut packages = self.packages.iter();
        let record = packages.find(|record| record.key.mod_id == *id);
        record.map_or(id.as_str(), |record| &record.name)
    }

    /// Inserts a validated package release, replacing metadata for the same key.
    pub fn import_package(&mut self, package: PackageRecord) -> Result<(), LibraryError> {
        validate_package(&package)?;
        let mut candidate = self.clone();
        if let Some(existing) = candidate
            .packages
            .iter_mut()
            .find(|existing| existing.key == package.key)
        {
            *existing = package;
        } else {
            check_count("packages", candidate.packages.len() + 1, MAX_PACKAGES)?;
            candidate.packages.push(package);
            candidate
                .packages
                .sort_by(|left, right| left.key.cmp(&right.key));
        }
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    /// Removes one package release when no profile still references it.
    pub fn remove_package(&mut self, key: &PackageKey) -> Result<PackageRecord, LibraryError> {
        if self
            .profiles
            .iter()
            .flat_map(|profile| &profile.mods)
            .any(|selection| &selection.package == key)
        {
            return Err(LibraryError::PackageInUse(
                key.mod_id.clone(),
                key.version.clone(),
            ));
        }
        let index = self
            .packages
            .iter()
            .position(|package| &package.key == key)
            .ok_or_else(|| LibraryError::UnknownPackage(key.mod_id.clone(), key.version.clone()))?;
        Ok(self.packages.remove(index))
    }

    /// Explicitly detaches one exact release from every profile before forgetting it.
    /// Work on a candidate so a validation error never leaves partial removals.
    pub fn remove_package_with_selections(
        &mut self,
        key: &PackageKey,
    ) -> Result<PackageRecord, LibraryError> {
        self.package(key)?;
        let mut candidate = self.clone();
        for profile in &mut candidate.profiles {
            if profile
                .mods
                .iter()
                .any(|selection| &selection.package == key)
            {
                profile.mods.retain(|selection| &selection.package != key);
                profile.arrange(&profile.listed_mods());
            }
        }
        let removed = candidate.remove_package(key)?;
        candidate.validate()?;
        *self = candidate;
        Ok(removed)
    }

    pub(super) fn package(&self, key: &PackageKey) -> Result<&PackageRecord, LibraryError> {
        self.packages
            .iter()
            .find(|package| &package.key == key)
            .ok_or_else(|| LibraryError::UnknownPackage(key.mod_id.clone(), key.version.clone()))
    }

    pub(super) fn profile(&self, id: ProfileId) -> Result<&ModProfile, LibraryError> {
        self.profiles
            .iter()
            .find(|profile| profile.id == id)
            .ok_or(LibraryError::UnknownProfile(id))
    }

    pub(super) fn profile_mut(&mut self, id: ProfileId) -> Result<&mut ModProfile, LibraryError> {
        self.profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .ok_or(LibraryError::UnknownProfile(id))
    }

    pub(super) fn selection_mut(
        &mut self,
        profile_id: ProfileId,
        mod_id: &ModId,
    ) -> Result<&mut ProfileMod, LibraryError> {
        self.profile_mut(profile_id)?
            .mods
            .iter_mut()
            .find(|selection| &selection.package.mod_id == mod_id)
            .ok_or_else(|| LibraryError::ModNotAssigned(mod_id.clone()))
    }
}
