//! Builds one mod in a temporary folder, to see if it can be installed.

use moogle_adapter_pc::lua_backend::{BackendFiles, BackendInputs};
use moogle_adapter_pc::{Observer, PcAdapter, PlanParts, edition_for_game, has_changed_packages};
use moogle_domain::{InstallationId, PatchOperation, PatchPlan};
use moogle_mod_package::{ModPackage, PackageLimits, VariantManifest};
use moogle_profile_planner::ProfilePackages;
use std::path::Path;

use crate::Result;
use crate::arguments::CheckMod;
use crate::games::Game;
use crate::output::progress;

pub fn package(game: &Game, options: &CheckMod) -> Result<()> {
    let CheckMod {
        folder, variant, ..
    } = options;
    let package = ModPackage::open(&options.package, &PackageLimits::default())?;
    if !package.manifest().dependencies.is_empty() {
        return Err("Use profile resolution for packages with dependencies".into());
    }
    let mut variants = package.manifest().variants.iter();
    let selected = variants
        .find(|candidate| candidate.id == *variant)
        .ok_or("Variant not found")?;
    if !is_for_game(selected, game) {
        return Err(format!("Variant does not target {}", game.release).into());
    }
    let mod_id = &package.manifest().id;
    let operations = selected.operations.iter().map(|operation| PatchOperation {
        source_mod: mod_id.clone(),
        target: operation.target(),
        action: operation.action(mod_id),
    });
    let installation = InstallationId::new();
    let plan = PatchPlan::new(installation, operations.collect())?;
    let mut packages = ProfilePackages::default();
    packages.add(package, variant)?;

    let mut report = progress();
    let adapter = PcAdapter::open(
        game.id,
        &folder.root,
        &folder.language,
        installation,
        &mut |_| true,
    )?;
    packages.check_installation(adapter.fingerprint())?;
    let structured = !has_changed_packages(&folder.root)?;
    let parts = adapter.split_plan(&plan, true, structured, &mut |_| true)?;
    adapter.validate_plan(&parts.native, &mut |_| true)?;
    if parts.needs_runtime() {
        let root = &folder.root;
        check_runtime_files(&adapter, root, game.id, &parts, &packages, &mut report)?;
    }
    let prepared = adapter.prepare(
        &parts.native,
        &packages,
        &options.staging_parent,
        &mut report,
    )?;
    println!(
        "Dry run passed: {} native files, {} data overlays, {} Lua scripts and {} runtime files structurally validated.",
        prepared.build().changes.len(),
        parts.overlays.len(),
        parts.scripts.len(),
        parts.plugins.len(),
    );
    for change in &prepared.build().changes {
        println!("  {}", change.destination.as_path().display());
    }
    drop(prepared);
    println!(
        "Temporary staging removed. No runtime was downloaded or executed; no game files changed, installed or launched."
    );
    Ok(())
}

fn is_for_game(variant: &VariantManifest, game: &Game) -> bool {
    let editions = &variant.editions;
    let is_edition = |edition: &str| Some(edition) == edition_for_game(game.id);
    variant.games.iter().any(|id| id.as_str() == game.id)
        && (editions.is_empty() || editions.iter().any(|edition| is_edition(edition.as_str())))
}

/// Prepares the files that Panacea and LuaBackend would load, and discards them. It does not
/// download or run anything.
pub fn check_runtime_files(
    adapter: &PcAdapter,
    root: &Path,
    game: &str,
    parts: &PlanParts,
    packages: &ProfilePackages,
    report: &mut Observer<'_>,
) -> Result<()> {
    let inputs =
        BackendInputs::new(&parts.scripts, &parts.plugins, &parts.overlays).with_originals(adapter);
    BackendFiles::prepare_existing_with_overlays(root, game, inputs, packages, report)?;
    Ok(())
}
