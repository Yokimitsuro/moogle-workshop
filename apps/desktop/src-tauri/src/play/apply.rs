use moogle_adapter_kh1_pc::lua_backend;
use moogle_adapter_unreal_pak::edition_for_game as unreal_edition_for_game;
use moogle_domain::{InstallationId, ProfileId};
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_profile_planner::{package_record, prepare_profile_plan_with_progress};
use moogle_transaction::{FileInstaller, InstallControl, InstallEvent, TransactionState};
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use std::path::Path;
use std::sync::Mutex;

use super::Result;
use super::adapter::{Packages, PcAdapter, edition_for_game};
use super::jobs::Job;
use super::restore::{
    estimated_install_work, has_managed_container_snapshot, profile_installer,
    restore_originals_for_job,
};
use super::status::status;
use super::unreal::apply_unreal;
use crate::play::approved_code::{ApprovedCode, Review, ReviewedMod, external_code};

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Preparation {
    Ready,
    LuaConsent {
        key: String,
        version: String,
        #[serde(rename = "panaceaVersion")]
        panacea_version: Option<String>,
        #[serde(rename = "installPanacea")]
        install_panacea: bool,
        mods: Vec<ReviewedMod>,
        #[serde(rename = "loaderChanged")]
        loader_changed: bool,
        #[serde(rename = "existingRuntime")]
        existing_runtime: bool,
        #[serde(rename = "replacementFiles")]
        replacement_files: Vec<String>,
    },
}

pub(super) fn apply(
    library: &moogle_library::ModLibrary,
    profile_id: ProfileId,
    root: &Path,
    language: &str,
    stage: &Path,
    job: &Job,
    before_commit: &mut dyn FnMut() -> Result<()>,
) -> Result<()> {
    match apply_with_runtime(
        library,
        profile_id,
        root,
        language,
        stage,
        job,
        before_commit,
        false,
        None, None,
    )? {
        Preparation::Ready => Ok(()),
        Preparation::LuaConsent { .. } => Err("Native runtime installation or external code requires explicit consent. Use Play to review and approve this profile.".into()),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn apply_with_runtime(
    library: &moogle_library::ModLibrary,
    profile_id: ProfileId,
    root: &Path,
    language: &str,
    stage: &Path,
    job: &Job,
    before_commit: &mut dyn FnMut() -> Result<()>,
    prefer_direct_overlays: bool,
    lua_consent_key: Option<&str>,
    approved: Option<&ApprovedCode>,
) -> Result<Preparation> {
    let profile = library
        .profiles
        .iter()
        .find(|p| p.id == profile_id)
        .ok_or("Profile not found")?;
    let game = profile
        .game
        .as_ref()
        .map(|game| game.as_str())
        .ok_or("Profile has no target game.")?;
    if unreal_edition_for_game(game).is_some() {
        return apply_unreal(library, profile_id, root, stage, job, before_commit);
    }
    let edition = edition_for_game(game).ok_or(
        "Installation currently supports direct PC remastered replacements for KH1, Re:Chain of Memories, KH2, BBS FINAL MIX and Dream Drop Distance only.",
    )?;
    if profile.edition.as_str() != edition {
        return Err("The profile edition does not match the selected game installation.".into());
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled.".into());
    }
    if !profile.mods.iter().any(|m| m.enabled) {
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
                .any(|j| {
                    !matches!(
                        j.state(),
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
    let adapter = PcAdapter::open(game, root, language, id, &mut |e| {
        job.report_work(e.phase, e.completed, e.total)
    })?;
    let prepared = prepare_profile_plan_with_progress(
        library,
        profile_id,
        id,
        &PackageLimits::default(),
        &mut |done, total| job.report("verifying-packages", done, total),
    )
    .map_err(|e| e.to_string())?;
    let outcome = prepared
        .outcome
        .ok_or("Resolve profile compatibility problems before installing.")?;
    let mut packages = Packages(vec![]);
    for selection in &prepared.resolution.ordered {
        let record = library
            .packages
            .iter()
            .find(|r| r.key == selection.package)
            .ok_or("Resolved package missing")?;
        let package =
            ModPackage::open(&record.path, &PackageLimits::default()).map_err(|e| e.to_string())?;
        if package_record(&package) != *record {
            return Err("Package changed since import".into());
        }
        let variant = package
            .manifest()
            .variants
            .iter()
            .find(|v| v.id == selection.variant_id)
            .ok_or("Variant missing")?;
        // Do not trust a UI store label as proof of store/build compatibility.
        if !variant.stores.is_empty() {
            return Err("Store-restricted mods require verified store evidence; this installation has not been authorized.".into());
        }
        if !variant.builds.is_empty() && !variant.builds.iter().any(|b| b == adapter.fingerprint())
        {
            return Err("Mod does not match this installation fingerprint.".into());
        }
        packages.0.push(package);
    }
    let (reviewed_assets, scripts, plugins) =
        lua_backend::partition(&outcome.plan, game).map_err(|e| e.to_string())?;
    // An older snapshot may still have patched HED/PKG files, so this one change
    // keeps recipes native instead of building an overlay from them.
    let prefer_structured_overlays =
        prefer_direct_overlays && !has_managed_container_snapshot(root)?;
    let (asset_plan, overlays) = adapter.partition_panacea_overlays(
        &reviewed_assets,
        prefer_direct_overlays,
        prefer_structured_overlays,
        &mut |event| job.report_work(event.phase, event.completed, event.total),
    )?;
    // A committed selection is reused only while every installed file is intact.
    let mut intact = true;
    let loader_state = if scripts.is_empty() && plugins.is_empty() && overlays.is_empty() {
        None
    } else {
        let mut managed = Vec::new();
        if let Some(installer) = profile_installer(root)? {
            let journals = installer
                .transactions()
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|journal| journal.state() == TransactionState::Committed)
                .collect::<Vec<_>>();
            let mut entries = 0_usize;
            let mut total = 0_u64;
            for journal in &journals {
                let (journal_entries, journal_total) = installer
                    .estimated_verify_work(journal.id)
                    .map_err(|e| e.to_string())?;
                entries = entries
                    .checked_add(journal_entries)
                    .ok_or("Installation progress entry count overflow")?;
                total = total
                    .checked_add(journal_total)
                    .ok_or("Installation progress byte count overflow")?;
            }
            if !journals.is_empty() {
                job.begin_work(entries, total);
            }
            for journal in journals {
                let inspection = installer
                    .inspect_committed(journal.id, &mut |e| job.event(e))
                    .map_err(|e| e.to_string())?;
                intact &= inspection.intact;
                managed.extend(lua_backend::managed_originals(inspection));
            }
            if !managed.is_empty() {
                job.report_terminal("verified");
            }
        }
        Some(
            lua_backend::inspect_installation_with_overlays(
                root,
                &managed,
                game,
                !scripts.is_empty(),
                &plugins,
                &overlays,
                &mut |e| job.report_work(e.phase, e.completed, e.total),
            )
            .map_err(|e| e.to_string())?,
        )
    };
    let profile_cache = stage
        .parent()
        .ok_or("Profile staging directory has no parent")?
        .join("pc-hd-profile-cache");
    // Everything that determines the prepared files, and nothing else: another
    // mod manager may rewrite the runtime settings without invalidating them.
    let cache_key = moogle_domain::Digest::new(
        Sha256::digest(
            serde_json::to_vec(&(
                "pc-hd-profile-data-v1",
                game,
                reviewed_assets.operations(),
                asset_plan.operations(),
                overlays
                    .iter()
                    .map(lua_backend::Overlay::destination)
                    .collect::<Vec<_>>(),
                overlays
                    .iter()
                    .any(lua_backend::Overlay::reads_original_files)
                    .then(|| adapter.fingerprint()),
                plugins
                    .iter()
                    .map(|plugin| (&plugin.destination, &plugin.content))
                    .collect::<Vec<_>>(),
            ))
            .map_err(|e| e.to_string())?,
        )
        .into(),
    );
    // Include the verified, ordered content, game, language and executable identity.
    // A renamed profile does not cause rebuilding; toggles/order/content changes do.
    let key = moogle_domain::Digest::new(
        Sha256::digest(
            serde_json::to_vec(&(
                "pc-hd-selection-v11",
                lua_backend::ARCHIVE_SHA256,
                moogle_external_tools::panacea::ARCHIVE_SHA256,
                loader_state.as_ref().map(|state| state.originals()),
                loader_state.as_ref().map(|state| state.runtime_identity()),
                root.canonicalize().map_err(|e| e.to_string())?,
                profile_id,
                game,
                edition,
                prefer_direct_overlays,
                language,
                adapter.executable_digest(),
                outcome.plan.operations(),
            ))
            .map_err(|e| e.to_string())?,
        )
        .into(),
    );
    if let Some(installer) = FileInstaller::open_existing(root).map_err(|e| e.to_string())? {
        let installed = installer
            .transactions()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|j| j.state() == TransactionState::Committed)
            .collect::<Vec<_>>();
        if intact && installed.len() == 1 && installed[0].selection_key == Some(key) {
            let cache_ready = if prefer_direct_overlays
                && loader_state
                    .as_ref()
                    .is_some_and(lua_backend::LoaderState::uses_profile_cache)
            {
                lua_backend::verify_profile_cache(&profile_cache, cache_key, &mut |event| {
                    job.report_work(event.phase, event.completed, event.total)
                })
                .map_err(|error| error.to_string())?
            } else {
                true
            };
            if !cache_ready {
                job.report("rebuilding-profile-cache", 0, 0);
            } else {
                // Native runtime ownership inspection above already verified the committed snapshot.
                if loader_state.is_none() {
                    let (entries, total) = installer
                        .estimated_verify_work(installed[0].id)
                        .map_err(|e| e.to_string())?;
                    job.begin_work(entries, total);
                    installer
                        .verify_committed(installed[0].id, &mut |e| job.event(e))
                        .map_err(|e| e.to_string())?;
                    job.report_terminal("verified");
                }
                before_commit()?;
                return Ok(Preparation::Ready);
            }
        }
    }
    // Reject unsupported/absent targets before restoring the user's current profile.
    adapter
        .validate_plan(&asset_plan, &mut |e| {
            job.report_work(e.phase, e.completed, e.total)
        })
        .map_err(|e| e.to_string())?;
    let mut authorized = Vec::new();
    let backend_files = if scripts.is_empty() && plugins.is_empty() && overlays.is_empty() {
        None
    } else {
        let install_panacea = loader_state
            .as_ref()
            .is_some_and(|state| state.requires_panacea_install());
        let needs_native_consent = !scripts.is_empty() || !plugins.is_empty() || install_panacea;
        let state = loader_state.as_ref().ok_or("Lua review missing")?;
        let code = external_code(game, &scripts, &plugins, state, library);
        let review = Review::new(&code, approved);
        if needs_native_consent
            && !review.approved
            && lua_consent_key != Some(key.to_string().as_str())
        {
            return Ok(Preparation::LuaConsent {
                key: key.to_string(),
                version: lua_backend::VERSION.into(),
                panacea_version: install_panacea
                    .then(|| moogle_external_tools::panacea::VERSION.into()),
                install_panacea,
                existing_runtime: loader_state
                    .as_ref()
                    .is_some_and(|state| state.reuses_existing_runtime()),
                replacement_files: loader_state
                    .as_ref()
                    .map(|state| state.replacement_files())
                    .unwrap_or_default(),
                mods: review.mods,
                loader_changed: review.loader_changed,
            });
        }
        if needs_native_consent {
            authorized = code;
        }
        let mut inputs = lua_backend::BackendInputs::new(&scripts, &plugins, &overlays)
            .with_originals(adapter.original_assets());
        if prefer_direct_overlays {
            inputs = inputs.with_profile_cache(&profile_cache, cache_key);
        }
        let files = if state.requires_panacea_install() {
            let archive = crate::downloads::panacea::load(
                &stage.join("runtime-cache"),
                &mut |done, total| job.report("downloading-panacea", done, total),
            )?;
            let payload = moogle_external_tools::panacea::decode_windows_x86_64(&archive)
                .map_err(|error| error.to_string())?;
            let lua_archive = if scripts.is_empty() {
                None
            } else {
                Some(crate::downloads::lua_backend::load(
                    &stage.join("runtime-cache"),
                    &mut |done, total| job.report("downloading-lua", done, total),
                )?)
            };
            lua_backend::BackendFiles::prepare_managed_panacea(
                payload,
                lua_archive.as_deref(),
                root,
                game,
                inputs,
                &packages,
                &mut |e| job.report_work(e.phase, e.completed, e.total),
            )
        } else if state.reuses_existing_runtime() {
            lua_backend::BackendFiles::prepare_existing_with_overlays(
                root,
                game,
                inputs,
                &packages,
                &mut |e| job.report_work(e.phase, e.completed, e.total),
            )
        } else {
            let archive = crate::downloads::lua_backend::load(
                &stage.join("runtime-cache"),
                &mut |done, total| job.report("downloading-lua", done, total),
            )?;
            lua_backend::BackendFiles::prepare_with_overlays(
                &archive,
                root,
                game,
                inputs,
                &packages,
                &mut |e| job.report_work(e.phase, e.completed, e.total),
            )
        };
        Some(files.map_err(|e| e.to_string())?)
    };
    before_commit()?;
    if !status(root)?.transactions.is_empty() {
        restore_originals_for_job(root, job)?;
        job.reopen_cancellation();
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled; the game will not start.".into());
    }
    // Reopen the original containers after restoration, never stack on patched files.
    let adapter = PcAdapter::open(game, root, language, id, &mut |e| {
        job.report_work(e.phase, e.completed, e.total)
    })?;
    let mut built = adapter
        .prepare(&asset_plan, &packages, stage, &mut |e| {
            job.report_work(e.phase, e.completed, e.total)
        })
        .map_err(|e| e.to_string())?;
    if let Some(files) = backend_files {
        let reviewed = loader_state.as_ref().ok_or("Lua review missing")?;
        built = built
            .with_lua_backend_and_overlays(files, reviewed, &mut |e| {
                job.report_work(e.phase, e.completed, e.total)
            })
            .map_err(|e| e.to_string())?;
    }
    if built.build().changes.is_empty() {
        return Ok(Preparation::Ready);
    }
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled before game writes.".into());
    }
    before_commit()?;
    let (entries, total) = estimated_install_work(root, built.build())?;
    job.begin_work(entries, total);
    let process_error = Mutex::new(None);
    let transaction = built
        .install(
            &mut |e| job.report_work(e.phase, e.completed, e.total),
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
        .map_err(|e| {
            let error = process_error.into_inner().unwrap_or_default();
            error.map_or_else(|| e.to_string(), |reason| format!("{reason} — {e}"))
        })?;
    FileInstaller::open_existing(root)
        .map_err(|e| e.to_string())?
        .ok_or("Committed journal missing")?
        .remember_selection(transaction, key)
        .map_err(|e| e.to_string())?;
    if let Some(approved) = approved {
        // The game is ready. If this cannot be saved, the next change asks again.
        let _ = approved.remember(&authorized);
    }
    if prefer_direct_overlays && profile_cache.is_dir() {
        // The switch is complete. Old prepared files only cost disk space, so
        // a failure here is retried by the next switch.
        let _ = lua_backend::prune_profile_caches(&profile_cache);
    }
    Ok(Preparation::Ready)
}
