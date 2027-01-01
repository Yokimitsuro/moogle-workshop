//! Adding, renaming and removing profiles.

use moogle_domain::{EditionId, GameId, ProfileId};
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::error::LibraryError;
use crate::library::ModLibrary;
use crate::limits::MAX_PROFILES;
use crate::profile::ModProfile;
use crate::validate::{check_count, validate_folder_mods, validate_installation, validate_text};

impl ModLibrary {
    /// Creates and activates an empty profile.
    pub fn create_profile(
        &mut self,
        name: impl Into<String>,
        edition: EditionId,
    ) -> Result<ProfileId, LibraryError> {
        let name = name.into();
        validate_text("profile name", &name)?;
        check_count("profiles", self.profiles.len() + 1, MAX_PROFILES)?;
        let id = ProfileId::new();
        self.profiles.push(ModProfile {
            id,
            name,
            edition,
            game: None,
            installation: None,
            own_saves: false,
            mods: Vec::new(),
            folder_mods: BTreeMap::new(),
            folder_order: BTreeMap::new(),
        });
        self.active_profile = Some(id);
        Ok(id)
    }

    /// Creates and activates a profile scoped to a concrete game and edition.
    pub fn create_game_profile(
        &mut self,
        name: impl Into<String>,
        edition: EditionId,
        game: GameId,
    ) -> Result<ProfileId, LibraryError> {
        let id = self.create_profile(name, edition)?;
        self.profile_mut(id)?.game = Some(game);
        Ok(id)
    }

    /// Renames metadata only, preserving selections and game identity.
    pub fn rename_profile(
        &mut self,
        id: ProfileId,
        name: impl Into<String>,
    ) -> Result<(), LibraryError> {
        let name = name.into().trim().to_owned();
        validate_text("profile name", &name)?;
        self.profile_mut(id)?.name = name;
        Ok(())
    }

    /// Chooses the folder of the game that the profile uses. `None` is the usual one.
    pub fn set_profile_installation(
        &mut self,
        id: ProfileId,
        installation: Option<PathBuf>,
    ) -> Result<(), LibraryError> {
        validate_installation(installation.as_deref())?;
        self.profile_mut(id)?.installation = installation;
        Ok(())
    }

    /// Chooses whether the profile has saves for itself.
    pub fn set_own_saves(&mut self, id: ProfileId, own: bool) -> Result<(), LibraryError> {
        self.profile_mut(id)?.own_saves = own;
        Ok(())
    }

    /// Turns on or off a mod that the player put in the folder of the game.
    pub fn set_folder_mod_enabled(
        &mut self,
        id: ProfileId,
        folder: String,
        enabled: bool,
    ) -> Result<(), LibraryError> {
        let mut choices = self.profile(id)?.folder_mods.clone();
        choices.insert(folder, enabled);
        validate_folder_mods(choices.keys())?;
        self.profile_mut(id)?.folder_mods = choices;
        Ok(())
    }

    /// Removes a profile, never its packages or installed game files.
    pub fn delete_profile(&mut self, id: ProfileId) -> Result<(), LibraryError> {
        let index = self
            .profiles
            .iter()
            .position(|profile| profile.id == id)
            .ok_or(LibraryError::UnknownProfile(id))?;
        self.profiles.remove(index);
        if self.active_profile == Some(id) {
            self.active_profile = None;
        }
        Ok(())
    }

    /// Selects an existing profile for the UI.
    pub fn set_active_profile(&mut self, profile: ProfileId) -> Result<(), LibraryError> {
        self.profile(profile)?;
        self.active_profile = Some(profile);
        Ok(())
    }
}
