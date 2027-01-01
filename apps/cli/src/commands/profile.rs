//! Says if a saved profile can be installed, and how.

use moogle_adapter_pc::lua_backend::{LoaderState, inspect_installation};
use moogle_adapter_pc::{InstalledFiles, Observer, PcAdapter, PlanParts, has_changed_packages};
use moogle_adapter_pc::{inspect_installed, open_installer};
use moogle_domain::{InstallationId, ProfileId};
use moogle_library_store::LibraryStore;
use moogle_mod_package::PackageLimits;
use moogle_profile_planner::{ProfilePackages, prepare_profile_plan};
use moogle_transaction::InstallControl;
use std::path::Path;

use super::check::check_runtime_files;
use crate::Result;
use crate::arguments::SavedProfile;
use crate::output::{progress, yes_no};

/// A profile that can be installed.
struct Profile<'a> {
    root: &'a Path,
    game: String,
    adapter: PcAdapter,
    packages: ProfilePackages,
    operations: usize,
    parts: PlanParts,
    /// The packages of the game have changes of the installed profile.
    changed_packages: bool,
}

impl<'a> Profile<'a> {
    fn open(saved: &'a SavedProfile, without_game: &'static str) -> Result<Self> {
        let library = LibraryStore::new(saved.library.clone())?.load()?;
        let id = saved.profile.parse::<ProfileId>()?;
        let mut profiles = library.profiles.iter();
        let profile = profiles
            .find(|profile| profile.id == id)
            .ok_or("Profile not found")?;
        let game = profile.game.as_ref().ok_or(without_game)?.to_string();
        let installation = InstallationId::new();
        let root = &saved.folder.root;
        let adapter = PcAdapter::open(
            &game,
            root,
            &saved.folder.language,
            installation,
            &mut |_| true,
        )?;
        let prepared = prepare_profile_plan(&library, id, installation, &PackageLimits::default())?;
        let plan = prepared
            .outcome
            .ok_or("Profile has blocking dependency or conflict issues")?
            .plan;
        prepared
            .packages
            .check_installation(adapter.fingerprint())?;
        let changed_packages = has_changed_packages(root)?;
        let parts = adapter.split_plan(&plan, true, !changed_packages, &mut |_| true)?;
        adapter.validate_plan(&parts.native, &mut |_| true)?;
        Ok(Self {
            root,
            game,
            adapter,
            packages: prepared.packages,
            operations: plan.operations().len(),
            parts,
            changed_packages,
        })
    }

    /// Panacea and LuaBackend, as they are in the game.
    fn runtime(&self, observer: &mut Observer<'_>) -> Result<LoaderState> {
        let installed = match open_installer(self.root)? {
            Some(installer) => inspect_installed(&installer, &mut |_| InstallControl::Continue)?,
            None => InstalledFiles::default(),
        };
        Ok(inspect_installation(
            self.root,
            &installed.originals,
            &self.game,
            &self.parts.runtime_inputs(),
            observer,
        )?)
    }
}

pub fn audit(saved: &SavedProfile) -> Result<()> {
    let profile = Profile::open(saved, "Legacy collection-wide profiles cannot be audited")?;
    let parts = &profile.parts;
    println!("Profile audit — read only");
    println!("Game: {}", profile.game);
    println!("Verified packages: {}", profile.packages.len());
    println!("Planned operations: {}", profile.operations);
    println!("Managed overlays: {}", parts.overlays.len());
    println!("Runtime scripts: {}", parts.scripts.len());
    println!(
        "Managed runtime files: {}",
        parts.modules.len() + parts.plugins.len()
    );
    println!("Videos: {}", parts.videos.len());
    println!("Legacy container snapshot: {}", profile.changed_packages);
    let native = parts.native.operations();
    println!("Native container operations: {}", native.len());
    println!(
        "Container rebuilds required: {}",
        yes_no(!native.is_empty())
    );
    if parts.needs_runtime() {
        let runtime = profile.runtime(&mut |_| true)?;
        println!("Runtime required: yes");
        println!("Runtime mode: {}", runtime_mode(&runtime));
        println!(
            "Existing runtime reusable: {}",
            yes_no(runtime.reuses_existing_runtime())
        );
        println!(
            "Panacea installation required: {}",
            yes_no(runtime.requires_panacea_install())
        );
        println!(
            "Runtime files requiring backup: {}",
            runtime.replacement_files().len()
        );
        println!(
            "Profile cache required: {}",
            yes_no(runtime.uses_profile_cache())
        );
    } else {
        println!("Runtime required: no");
    }
    println!("No game or library files changed.");
    Ok(())
}

pub fn check(saved: &SavedProfile, staging_parent: &Path) -> Result<()> {
    let profile = Profile::open(saved, "Legacy collection-wide profiles cannot be checked")?;
    let Profile {
        root,
        game,
        adapter,
        packages,
        parts,
        ..
    } = &profile;
    let mut report = progress();
    if parts.needs_runtime() {
        let runtime = profile.runtime(&mut report)?;
        check_runtime_files(adapter, root, game, parts, packages, &mut report)?;
        println!("Runtime mode: {}", runtime_mode(&runtime));
    }
    let prepared = adapter.prepare(&parts.native, packages, staging_parent, &mut report)?;
    println!("Profile dry run passed — read only");
    println!("Game: {game}");
    println!("Verified packages: {}", packages.len());
    println!("Planned operations: {}", profile.operations);
    println!("Native staged files: {}", prepared.build().changes.len());
    println!("Managed overlays: {}", parts.overlays.len());
    println!("Runtime scripts: {}", parts.scripts.len());
    println!(
        "Managed runtime files: {}",
        parts.modules.len() + parts.plugins.len()
    );
    println!("Videos: {}", parts.videos.len());
    drop(prepared);
    println!(
        "Temporary staging removed. No runtime was downloaded or executed; no game or library files changed, installed or launched."
    );
    Ok(())
}

fn runtime_mode(runtime: &LoaderState) -> &'static str {
    if runtime.reuses_existing_runtime() {
        "reuse existing Panacea runtime"
    } else if runtime.requires_panacea_install() {
        "install managed Panacea runtime"
    } else {
        "install managed standalone Lua runtime"
    }
}
