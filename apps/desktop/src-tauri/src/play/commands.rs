use moogle_domain::{ProfileId, TransactionId};
use std::path::Path;
use std::sync::Arc;
use tauri::Manager;

use super::Result;
use super::apply::apply;
use super::clients::require_stopped_clients;
use super::jobs::{Job, Jobs, Progress, Running};
use super::restore::restore_originals_for_job;
use super::status::{Status, status};
use crate::library::store::{LibraryWrite, app_library_store};

#[tauri::command]
pub async fn profile_install_status(root: String) -> Result<Status> {
    tauri::async_runtime::spawn_blocking(move || status(Path::new(&root)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn profile_install_progress(jobs: tauri::State<'_, Jobs>) -> Result<Option<Progress>> {
    let slot = jobs.0.lock().map_err(|e| e.to_string())?;
    slot.as_ref()
        .map(|j| {
            j.progress
                .lock()
                .map(|p| p.clone())
                .map_err(|e| e.to_string())
        })
        .transpose()
}

#[tauri::command]
pub fn cancel_profile_install(jobs: tauri::State<'_, Jobs>, operation_id: String) -> Result<()> {
    let slot = jobs.0.lock().map_err(|e| e.to_string())?;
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
    operation_id
        .parse::<TransactionId>()
        .map_err(|e| e.to_string())?;
    let job = Arc::new(Job::new(operation_id, !restore));
    {
        let jobs = app.state::<Jobs>();
        let mut slot = jobs.0.lock().map_err(|e| e.to_string())?;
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
                .map_err(|e| e.to_string())?;
            let library_write = app.state::<LibraryWrite>();
            let _guard = library_write.lock().map_err(|e| e.to_string())?;
            let library = app_library_store(&app)?.load().map_err(|e| e.to_string())?;
            let stage = app
                .path()
                .app_cache_dir()
                .map_err(|e| e.to_string())?
                .join("pc-hd-staging");
            std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
            apply(&library, profile, root, &language, &stage, &job, &mut guard)?;
        }
        status(root)
    })
    .await
    .map_err(|e| e.to_string())?
}
