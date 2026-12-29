use moogle_domain::TransactionId;
use moogle_external_tools::khmelonmix as tool;
use moogle_product_catalog::{DAYS_DS, RECODED_DS};
use moogle_transaction::InstallerScope;
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::Ordering;
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

use super::assets::{
    DownloadedAssets, downloaded_assets, stage_archive_assets, stage_local_assets,
};
use super::config::{InstallationConfig, load_config, save_config};
use super::install::{recover_incomplete, replace_assets, restore_scope};
use super::jobs::{Jobs, Progress, Running, start_job};
use super::legacy::{migrate_legacy_transactions, restore_legacy};
use super::mods::{Played, rom_of_profile};
use super::paths::{image_root, installation_root, tool_executable};
use super::release::{latest_release, pinned_executable_sha256, pinned_executable_size};
use super::setup::install;
use super::status::{Status, empty_status, status_for};
use super::{InstallMode, Result};
use crate::host::display_path;

const ASSETS_DOWNLOAD_URL: &str =
    "https://drive.google.com/drive/folders/1vQL7QZ0cQhjJ2TRFt_7u76yG9MGj6bkr?usp=sharing";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    current_version: String,
    latest_version: String,
    available: bool,
    release_url: String,
    assets_url: &'static str,
}

#[tauri::command]
pub async fn khmelonmix_update_status(app: tauri::AppHandle) -> Result<UpdateStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let current = load_config(&app)?
            .active_installation
            .map_or_else(|| tool::VERSION.into(), |installation| installation.version);
        let latest = latest_release()?;
        let current_version =
            semver::Version::parse(&current).unwrap_or_else(|_| semver::Version::new(0, 0, 0));
        let latest_version =
            semver::Version::parse(&latest.version).map_err(|error| error.to_string())?;
        Ok(UpdateStatus {
            current_version: current,
            latest_version: latest.version,
            available: latest_version > current_version,
            release_url: latest.release_url,
            assets_url: ASSETS_DOWNLOAD_URL,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn open_khmelonmix_assets_download(app: tauri::AppHandle) -> Result<()> {
    app.opener()
        .open_url(ASSETS_DOWNLOAD_URL, None::<String>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn khmelonmix_status(app: tauri::AppHandle, root: Option<String>) -> Result<Status> {
    tauri::async_runtime::spawn_blocking(move || {
        let config = load_config(&app)?;
        if let Some(installation) = config.active_installation {
            return status_for(&app, installation, true);
        }
        let Some(root) = root else {
            return Ok(empty_status());
        };
        status_for(
            &app,
            InstallationConfig {
                mode: InstallMode::Collection,
                root,
                version: tool::VERSION.into(),
                executable_size: pinned_executable_size(),
                executable_sha256: pinned_executable_sha256(),
                rom_directory: None,
            },
            false,
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_khmelonmix_rom_directory(
    app: tauri::AppHandle,
    directory: String,
) -> Result<Status> {
    tauri::async_runtime::spawn_blocking(move || {
        let roms = tool::inspect_rom_directory(Path::new(&directory))
            .map_err(|error| error.to_string())?;
        if roms.days.is_none() && roms.recoded.is_none() {
            return Err("The selected directory contains neither days.nds nor recoded.nds".into());
        }
        let mut config = load_config(&app)?;
        let installation = config
            .active_installation
            .as_mut()
            .ok_or("Install KHMelonMix before selecting Nintendo DS ROMs")?;
        installation.rom_directory = Some(display_path(&roms.path));
        save_config(&app, &config)?;
        status_for(
            &app,
            config
                .active_installation
                .ok_or("Missing KHMelonMix installation")?,
            true,
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn khmelonmix_progress(jobs: tauri::State<'_, Jobs>) -> Result<Option<Progress>> {
    let slot = jobs.0.lock().map_err(|error| error.to_string())?;
    slot.as_ref()
        .map(|job| {
            job.progress
                .lock()
                .map(|progress| progress.clone())
                .map_err(|error| error.to_string())
        })
        .transpose()
}

#[tauri::command]
pub fn cancel_khmelonmix_operation(
    jobs: tauri::State<'_, Jobs>,
    operation_id: String,
) -> Result<()> {
    let slot = jobs.0.lock().map_err(|error| error.to_string())?;
    let job = slot.as_ref().ok_or("No KHMelonMix operation is running")?;
    let progress = job.progress.lock().map_err(|error| error.to_string())?;
    if progress.operation_id != operation_id {
        return Err("Operation changed".into());
    }
    if !progress.cancellable {
        return Err("Restoration must finish before closing".into());
    }
    job.cancel.store(true, Ordering::Release);
    Ok(())
}

#[tauri::command]
pub async fn install_khmelonmix(
    app: tauri::AppHandle,
    root: String,
    mode: InstallMode,
    confirmed_replacement: bool,
    operation_id: String,
) -> Result<Status> {
    if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        return Err("KHMelonMix installation is currently supported only on Windows x86-64".into());
    }
    let job = start_job(&app, operation_id, "checking")?;
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        install(&app, &job, mode, Path::new(&root), confirmed_replacement)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn install_khmelonmix_assets(
    app: tauri::AppHandle,
    operation_id: String,
) -> Result<Status> {
    let job = start_job(&app, operation_id, "checking")?;
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let config = load_config(&app)?;
        let installation = config
            .active_installation
            .ok_or("Install KHMelonMix before adding optional assets")?;
        let root = installation_root(installation.mode, Path::new(&installation.root))?;
        crate::play::require_stopped_clients(&root)?;
        recover_incomplete(&root, &job)?;
        migrate_legacy_transactions(&root, installation.mode)?;
        let staging = tempfile::TempDir::new_in(
            app.path()
                .app_cache_dir()
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        let downloads = app
            .path()
            .download_dir()
            .map_err(|error| error.to_string())?;
        let source = downloaded_assets(&downloads)?;
        let changes = match source {
            DownloadedAssets::Directory(directory) => {
                stage_local_assets(installation.mode, &root, &directory, staging.path(), &job)?
            }
            DownloadedAssets::Archive(archive) => {
                stage_archive_assets(installation.mode, &root, &archive, staging.path(), &job)?
            }
        };
        replace_assets(&root, installation.mode, staging.path(), changes, &job)?;
        status_for(&app, installation, true)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn remove_khmelonmix(app: tauri::AppHandle, operation_id: String) -> Result<Status> {
    let job = start_job(&app, operation_id, "checking")?;
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let mut config = load_config(&app)?;
        let installation = config
            .active_installation
            .clone()
            .ok_or("KHMelonMix is not configured")?;
        let root = installation_root(installation.mode, Path::new(&installation.root))?;
        crate::play::require_stopped_clients(&root)?;
        recover_incomplete(&root, &job)?;
        migrate_legacy_transactions(&root, installation.mode)?;
        for scope in [
            InstallerScope::ExternalAssets,
            InstallerScope::ExternalTools,
        ] {
            restore_scope(&root, scope, installation.mode, &job)?;
        }
        if installation.mode == InstallMode::Collection {
            let image = image_root(&root)?;
            restore_legacy(&image, &job)?;
        }
        config.active_installation = None;
        save_config(&app, &config)?;
        Ok(empty_status())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn launch_khmelonmix(
    app: tauri::AppHandle,
    game: String,
    profile_id: Option<String>,
) -> Result<()> {
    if app.state::<Jobs>().busy() || app.state::<crate::play::Jobs>().busy() {
        return Err("Wait for the active installation to finish".into());
    }
    let job = start_job(&app, TransactionId::new().to_string(), "checking")?;
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let config = load_config(&app)?;
        let installation = config
            .active_installation
            .ok_or("Install KHMelonMix before launching a Nintendo DS game")?;
        let current = status_for(&app, installation.clone(), true)?;
        if !current.installed {
            return Err("Install KHMelonMix before launching a Nintendo DS game".into());
        }
        // The status also covers a ROM folder saved by older versions.
        let directory = current
            .rom_directory
            .as_deref()
            .ok_or("Select a Nintendo DS ROM directory first")?;
        let roms =
            tool::inspect_rom_directory(Path::new(directory)).map_err(|error| error.to_string())?;
        let (rom, game) = match game.as_str() {
            "days" => (roms.days, DAYS_DS),
            "recoded" => (roms.recoded, RECODED_DS),
            _ => return Err("Unknown Nintendo DS game".into()),
        };
        let rom = rom.ok_or("The selected ROM is not available")?;
        let root = installation_root(installation.mode, Path::new(&installation.root))?;
        let executable = tool_executable(installation.mode, &root)?;
        let working_directory = executable
            .parent()
            .ok_or("Invalid KHMelonMix executable path")?;
        let rom = match profile_id {
            Some(profile) => rom_of_profile(
                &app,
                &job,
                &Played {
                    profile: &profile,
                    game,
                    original: &rom.path,
                    emulator: working_directory,
                },
            )?,
            None => rom.path,
        };
        std::process::Command::new(&executable)
            .current_dir(working_directory)
            .arg("-f")
            .arg(rom)
            .spawn()
            .map_err(|error| error.to_string())?;
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}
