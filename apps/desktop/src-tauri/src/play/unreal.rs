use moogle_adapter_unreal_pak::{UnrealPakAdapter, edition_for_game as unreal_edition_for_game};
use moogle_domain::{Digest, InstallationId, ProfileId};
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_profile_planner::{package_record, prepare_profile_plan_with_progress};
use moogle_transaction::{FileInstaller, InstallControl, InstallEvent, TransactionState};
use sha2::{Digest as _, Sha256};
use std::path::Path;
use std::sync::Mutex;

use super::Result;
use super::adapter::Packages;
use super::apply::Preparation;
use super::jobs::Job;
use super::restore::{estimated_install_work, restore_originals_for_job};
use super::status::status;

pub(super) fn apply_unreal(
    library: &moogle_library::ModLibrary,
    profile_id: ProfileId,
    root: &Path,
    stage: &Path,
    job: &Job,
    before_commit: &mut dyn FnMut() -> Result<()>,
) -> Result<Preparation> {
    let profile = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .ok_or("Profile not found")?;
    let game = profile
        .game
        .as_ref()
        .map(|game| game.as_str())
        .ok_or("Profile has no target game.")?;
    let edition = unreal_edition_for_game(game)
        .ok_or("Installing Unreal PAK profiles for this game is not supported.")?;
    if profile.edition.as_str() != edition {
        return Err("The profile edition does not match the selected game installation.".into());
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled.".into());
    }
    if !profile.mods.iter().any(|mod_entry| mod_entry.enabled) {
        before_commit()?;
        restore_originals_for_job(root, job)?;
        return Ok(Preparation::Ready);
    }
    let id =
        if let Some(installer) = FileInstaller::open_existing(root).map_err(|e| e.to_string())? {
            if installer
                .transactions()
                .map_err(|e| e.to_string())?
                .iter()
                .any(|journal| {
                    !matches!(
                        journal.state(),
                        TransactionState::Committed | TransactionState::RolledBack
                    )
                })
            {
                return Err(
                    "An interrupted installation needs recovery in Settings before playing.".into(),
                );
            }
            installer.installation_id()
        } else {
            InstallationId::new()
        };
    let adapter = UnrealPakAdapter::open(game, root, id, &mut |event| {
        job.report_work(event.phase, event.completed, event.total)
    })
    .map_err(|error| error.to_string())?;
    let prepared = prepare_profile_plan_with_progress(
        library,
        profile_id,
        id,
        &PackageLimits::default(),
        &mut |done, total| job.report("verifying-packages", done, total),
    )
    .map_err(|error| error.to_string())?;
    let outcome = prepared
        .outcome
        .ok_or("Resolve profile compatibility problems before installing.")?;
    let mut packages = Packages(Vec::new());
    for selection in &prepared.resolution.ordered {
        let record = library
            .packages
            .iter()
            .find(|record| record.key == selection.package)
            .ok_or("Resolved package missing")?;
        let package = ModPackage::open(&record.path, &PackageLimits::default())
            .map_err(|error| error.to_string())?;
        if package_record(&package) != *record {
            return Err("Package changed since import".into());
        }
        let variant = package
            .manifest()
            .variants
            .iter()
            .find(|variant| variant.id == selection.variant_id)
            .ok_or("Variant missing")?;
        if !variant.stores.is_empty() {
            return Err("Store-restricted mods require verified store evidence; this installation has not been authorized.".into());
        }
        if !variant.builds.is_empty()
            && !variant
                .builds
                .iter()
                .any(|build| build == adapter.fingerprint())
        {
            return Err("Mod does not match this installation fingerprint.".into());
        }
        packages.0.push(package);
    }
    let key = Digest::new(
        Sha256::digest(
            serde_json::to_vec(&(
                "unreal-pak-selection-v1",
                root.canonicalize().map_err(|error| error.to_string())?,
                profile_id,
                game,
                edition,
                adapter.executable_digest(),
                outcome.plan.operations(),
            ))
            .map_err(|error| error.to_string())?,
        )
        .into(),
    );
    if let Some(installer) =
        FileInstaller::open_existing(root).map_err(|error| error.to_string())?
    {
        let installed = installer
            .transactions()
            .map_err(|error| error.to_string())?
            .into_iter()
            .filter(|journal| journal.state() == TransactionState::Committed)
            .collect::<Vec<_>>();
        if installed.len() == 1 && installed[0].selection_key == Some(key) {
            let (entries, total) = installer
                .estimated_verify_work(installed[0].id)
                .map_err(|error| error.to_string())?;
            job.begin_work(entries, total);
            installer
                .verify_committed(installed[0].id, &mut |event| job.event(event))
                .map_err(|error| error.to_string())?;
            job.report_terminal("verified");
            before_commit()?;
            return Ok(Preparation::Ready);
        }
    }
    adapter
        .validate_plan(&outcome.plan, &mut |event| {
            job.report_work(event.phase, event.completed, event.total)
        })
        .map_err(|error| error.to_string())?;
    before_commit()?;
    if !status(root)?.transactions.is_empty() {
        restore_originals_for_job(root, job)?;
        job.reopen_cancellation();
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled; the game will not start.".into());
    }
    let adapter = UnrealPakAdapter::open(game, root, id, &mut |event| {
        job.report_work(event.phase, event.completed, event.total)
    })
    .map_err(|error| error.to_string())?;
    let built = adapter
        .prepare(&outcome.plan, &packages, stage, &mut |event| {
            job.report_work(event.phase, event.completed, event.total)
        })
        .map_err(|error| error.to_string())?;
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled before game writes.".into());
    }
    before_commit()?;
    let (entries, total) = estimated_install_work(root, built.build())?;
    job.begin_work(entries, total);
    let process_error = Mutex::new(None);
    let transaction = built
        .install(
            &mut |event| job.report_work(event.phase, event.completed, event.total),
            &mut |event| {
                if matches!(event, InstallEvent::BeforeReplace(_))
                    && let Err(error) = before_commit()
                {
                    *process_error.lock().expect("local error mutex") = Some(error);
                    return InstallControl::Cancel;
                }
                job.event(event)
            },
        )
        .map_err(|error| {
            let process_error = process_error.into_inner().unwrap_or_default();
            process_error.map_or_else(|| error.to_string(), |reason| format!("{reason} — {error}"))
        })?;
    FileInstaller::open_existing(root)
        .map_err(|error| error.to_string())?
        .ok_or("Committed journal missing")?
        .remember_selection(transaction, key)
        .map_err(|error| error.to_string())?;
    Ok(Preparation::Ready)
}
