//! Puts a profile in the game folder.

mod install;
mod pc;
mod ports;
mod unreal;
mod videos;

use moogle_adapter_ports::{Choices, Listed};
use moogle_domain::{Digest, InstallationId, PatchPlan, ProfileId};
use moogle_library::{ListedMod, ModLibrary, ModProfile};
use moogle_mod_package::PackageLimits;
use moogle_profile_planner::{ProfilePackages, read_profile_plan};
use serde::Serialize;
use std::path::Path;

use super::approved_code::{ApprovedCode, ReviewedMod};
use super::jobs::Job;
use super::restore::take_mods_out;
use super::{Explain, Result};
use crate::library::storage::PreparedFolders;

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Preparation {
    Ready,
    /// The person must accept the code of the mods first.
    #[serde(rename_all = "camelCase")]
    LuaConsent {
        key: String,
        version: String,
        panacea_version: Option<String>,
        install_panacea: bool,
        mods: Vec<ReviewedMod>,
        loader_changed: bool,
        existing_runtime: bool,
        replacement_files: Vec<String>,
    },
}

/// Called before each change in the game. It fails if the game or its store is open.
pub(super) type BeforeWrite<'a> = dyn FnMut() -> Result<()> + 'a;

/// What the person wants to play, and with which options.
pub(super) struct Request<'a> {
    pub(super) library: &'a ModLibrary,
    /// Without a profile, the game is played as it came.
    pub(super) profile: Option<ProfileId>,
    pub(super) root: &'a Path,
    /// A folder for temporary files.
    pub(super) stage: &'a Path,
    /// The files for Panacea stay here, to change of profile quickly.
    pub(super) prepared: &'a PreparedFolders,
    pub(super) job: &'a Job,
    /// Puts the files in a folder that Panacea reads, instead of inside the packages of the
    /// game. It is much faster.
    pub(super) prefer_direct_overlays: bool,
    /// The review that the person has just accepted.
    pub(super) consent: Option<&'a str>,
    /// The code that was accepted before.
    pub(super) approved: Option<&'a ApprovedCode>,
}

/// The game of the profile, with the identity of its folder.
struct Target<'a> {
    game: &'a str,
    edition: &'a str,
    profile: ProfileId,
    /// What to do with the mods of the player, for the games that have a folder for them.
    folder_mods: &'a Choices,
    installation: InstallationId,
}

fn folder_mods(profile: &ModProfile) -> Choices {
    let listed = profile.listed_mods().into_iter().map(|one| match one {
        ListedMod::Package(id) => Listed::Profile(id.to_string()),
        ListedMod::Folder(folder) => Listed::Player(folder),
    });
    Choices {
        enabled: profile.folder_mods.clone(),
        order: listed.collect(),
    }
}

impl Request<'_> {
    pub(super) fn apply(&self, before_write: &mut BeforeWrite<'_>) -> Result<Preparation> {
        let profiles = &self.library.profiles;
        let profile = profiles
            .iter()
            .find(|profile| Some(profile.id) == self.profile)
            .ok_or("Profile not found")?;
        let game = profile
            .game
            .as_ref()
            .map(|game| game.as_str())
            .ok_or("Profile has no target game.")?;
        let unreal = moogle_adapter_unreal_pak::edition_for_game(game);
        let port = moogle_adapter_ports::edition_for_game(game);
        let edition = unreal
            .or(port)
            .or_else(|| moogle_adapter_pc::edition_for_game(game))
            .ok_or("Installing mods for this game is not supported yet.")?;
        if profile.edition.as_str() != edition {
            return Err(
                "The profile edition does not match the selected game installation.".into(),
            );
        }
        if !self.job.report("checking", 0, 0) {
            return Err("Installation cancelled.".into());
        }
        if !profile.mods.iter().any(|entry| entry.enabled) {
            before_write()?;
            take_mods_out(self.root, &folder_mods(profile), self.job)?;
            return Ok(Preparation::Ready);
        }
        let target = Target {
            game,
            edition,
            profile: profile.id,
            folder_mods: &folder_mods(profile),
            installation: install::installation_id(self.root)?,
        };
        if unreal.is_some() {
            unreal::apply(self, &target, before_write)
        } else if port.is_some() {
            ports::apply(self, &target, before_write)
        } else {
            pc::apply(self, &target, before_write)
        }
    }

    /// The same, but it fails if the person must accept something.
    #[cfg(test)]
    pub(super) fn apply_without_review(&self, before_write: &mut BeforeWrite<'_>) -> Result<()> {
        match self.apply(before_write)? {
            Preparation::Ready => Ok(()),
            Preparation::LuaConsent { .. } => {
                Err("The code of the mods requires explicit consent.".into())
            }
        }
    }

    /// The changes of the profile, and the mods that they come from, already verified.
    fn plan(&self, target: &Target<'_>, fingerprint: &str) -> Result<(PatchPlan, ProfilePackages)> {
        let (plan, packages) = self.read_plan(target, fingerprint)?;
        self.verify(&packages, &|_| true)?;
        Ok((plan, packages))
    }

    /// The same, but `verify` must be called before using the files of the mods.
    fn read_plan(
        &self,
        target: &Target<'_>,
        fingerprint: &str,
    ) -> Result<(PatchPlan, ProfilePackages)> {
        let prepared = read_profile_plan(
            self.library,
            target.profile,
            target.installation,
            &PackageLimits::default(),
        )
        .explain()?;
        let outcome = prepared
            .outcome
            .ok_or("Resolve profile compatibility problems before installing.")?;
        prepared
            .packages
            .check_installation(fingerprint)
            .explain()?;
        Ok((outcome.plan, prepared.packages))
    }

    /// Reads the files of the mods that `is_used` accepts.
    fn verify(&self, packages: &ProfilePackages, is_used: &dyn Fn(Digest) -> bool) -> Result<()> {
        packages
            .verify(is_used, &mut |done, total| {
                self.job.report("verifying-packages", done, total)
            })
            .explain()
    }
}
