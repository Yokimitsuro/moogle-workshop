use moogle_domain::{ProfileId, TransactionId};
use std::path::Path;
use std::sync::Arc;
use tauri::Manager;

use super::apply::Request;
use super::clients::require_stopped_clients;
use super::jobs::{Job, Jobs, Progress, Running};
use super::restore::restore_originals_for_job;
use super::status::{Status, status};
use super::{Explain, Result};
use crate::library::storage::Storage;
use crate::library::store::{LibraryWrite, app_library_store};

#[tauri::command]
pub async fn profile_install_status(root: String) -> Result<Status> {
    tauri::async_runtime::spawn_blocking(move || status(Path::new(&root)))
        .await
        .explain()?
}

#[tauri::command]
pub fn profile_install_progress(jobs: tauri::State<'_, Jobs>) -> Result<Option<Progress>> {
    let slot = jobs.0.lock().explain()?;
    slot.as_ref()
        .map(|j| j.progress.lock().map(|p| p.clone()).explain())
        .transpose()
}

#[tauri::command]
pub fn cancel_profile_install(jobs: tauri::State<'_, Jobs>, operation_id: String) -> Result<()> {
    let slot = jobs.0.lock().explain()?;
    let job = slot.as_ref().ok_or("No installation is running")?;
    if job.operation_id != operation_id {
        return Err("Operation changed".into());
    }
    if !job.request_stop() {
        return Err("The game is already starting".into());
    }
    // Progress is advisory. Never make the cancellation command wait behind a
    // worker that is publishing frequent byte updates.
    if let Ok(mut progress) = job.progress.try_lock() {
        progress.phase = "cancelling".into();
        progress.cancellable = false;
    }
    Ok(())
}

#[tauri::command]
pub async fn run_profile_install(
    app: tauri::AppHandle,
    root: String,
    profile_id: Option<String>,
    language: String,
    restore: bool,
    confirmed: bool,
    operation_id: String,
) -> Result<Status> {
    if app.state::<crate::khmelonmix::Jobs>().busy() {
        return Err("A KHMelonMix operation is already running.".into());
    }
    if !confirmed {
        return Err(
            "Confirm the installation folder, close the game and pause game updates first.".into(),
        );
    }
    operation_id.parse::<TransactionId>().explain()?;
    let job = Arc::new(Job::new(operation_id, !restore));
    {
        let jobs = app.state::<Jobs>();
        let mut slot = jobs.0.lock().explain()?;
        if slot.is_some() {
            return Err("An installation is already running.".into());
        }
        *slot = Some(job.clone());
    }
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let root = Path::new(&root);
        require_stopped_clients(root)?;
        let steam = moogle_store_steam::ensure_installation_idle(root)?;
        let mut guard = || {
            require_stopped_clients(root)?;
            if moogle_store_steam::ensure_installation_idle(root)? != steam {
                return Err(
                    "Steam changed the installation metadata. No further changes will be applied."
                        .into(),
                );
            }
            Ok(())
        };
        if restore {
            restore_originals_for_job(root, &job)?;
        } else {
            let profile = profile_id
                .ok_or("Select a profile first")?
                .parse::<ProfileId>()
                .explain()?;
            let library_write = app.state::<LibraryWrite>();
            let _guard = library_write.lock().explain()?;
            let library = app_library_store(&app)?.load().explain()?;
            let stage = app.path().app_cache_dir().explain()?.join("pc-hd-staging");
            std::fs::create_dir_all(&stage).explain()?;
            let request = Request {
                library: &library,
                profile: Some(profile),
                root,
                language: &language,
                stage: &stage,
                prepared: &Storage::read(&app)?.prepared(),
                job: &job,
                prefer_direct_overlays: false,
                consent: None,
                approved: None,
            };
            request.apply_without_review(&mut guard)?;
        }
        status(root)
    })
    .await
    .explain()?
}
