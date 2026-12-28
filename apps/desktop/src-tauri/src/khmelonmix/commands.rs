use moogle_external_tools::khmelonmix as tool;
use moogle_transaction::{FileInstaller, InstallerScope, TransactionState};
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use std::path::Path;
use std::sync::atomic::Ordering;
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

use super::assets::{
    DownloadedAssets, downloaded_assets, stage_archive_assets, stage_local_assets,
};
use super::config::{InstallationConfig, load_config, save_config};
use super::install::{
    install_staged_files, recover_incomplete, remove_previous, replace_assets, restore_scope,
    stage_release,
};
use super::jobs::{Jobs, Progress, Running, start_job};
use super::legacy::{LEGACY_TARGET, migrate_legacy_transactions};
use super::paths::{
    assets_relative, executable_relative, image_root, installation_root, tool_executable,
};
use super::release::{
    latest_release, pinned_executable_sha256, pinned_executable_size, pinned_release,
};
use super::status::{Status, empty_status, inspect_managed, status_for};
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
        let root = installation_root(mode, Path::new(&root))?;
        let existing_config = load_config(&app)?.active_installation;
        let updating_same_installation = existing_config.as_ref().is_some_and(|installation| {
            installation.mode == mode && installation.root == display_path(&root)
        });
        if mode == InstallMode::Standalone {
            if !updating_same_installation {
                let entries = std::fs::read_dir(&root)
                    .map_err(|error| error.to_string())?
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(|error| error.to_string())?;
                if !entries.is_empty() {
                    return Err("Choose an empty folder for the standalone installation".into());
                }
            }
        } else {
            let _ = image_root(&root)?;
            crate::play::require_stopped_clients(&root)?;
        }
        recover_incomplete(&root, &job)?;
        migrate_legacy_transactions(&root, mode)?;
        let steam = if mode == InstallMode::Collection {
            Some(moogle_store_steam::ensure_installation_idle(&root)?)
        } else {
            None
        };
        let (managed, _, _) =
            inspect_managed(&root, executable_relative(mode), assets_relative(mode))?;
        let replacement = match mode {
            InstallMode::Collection => root.join(tool::COLLECTION_LAUNCHER_NAME),
            InstallMode::Standalone => root.join(tool::EXECUTABLE_NAME),
        };
        if replacement
            .try_exists()
            .map_err(|error| error.to_string())?
            && !managed
            && !updating_same_installation
            && !confirmed_replacement
        {
            return Err("Confirm the recoverable replacement before installing KHMelonMix".into());
        }

        let release = latest_release().unwrap_or_else(|_| pinned_release());
        let cache = app
            .path()
            .app_cache_dir()
            .map_err(|error| error.to_string())?
            .join("khmelonmix")
            .join(&release.version);
        let archive = crate::downloads::pinned::load(
            &crate::downloads::pinned::Spec {
                url: &release.url,
                size: release.size,
                sha256: &release.sha256,
                cache_name: "windows-x86_64.zip",
                label: "KHMelonMix",
            },
            &cache,
            &mut |completed, total| job.report("downloading", completed, total),
        )?;
        if !job.report("validating", 0, archive.len() as u64) {
            return Err("KHMelonMix installation cancelled".into());
        }
        let payload = if release.version == tool::VERSION
            && release.size == tool::WINDOWS_X86_64_ARCHIVE_SIZE
            && release.sha256 == tool::WINDOWS_X86_64_ARCHIVE_SHA256
        {
            tool::decode_windows_x86_64(&archive)
        } else {
            tool::decode_verified_windows_release(&archive, release.size, &release.sha256)
        }
        .map_err(|error| error.to_string())?;
        let executable_size = payload.executable().len() as u64;
        let executable_sha256 = format!("{:x}", Sha256::digest(payload.executable()));
        let staging = tempfile::TempDir::new_in(&cache).map_err(|error| error.to_string())?;

        crate::play::require_stopped_clients(&root)?;
        if steam.is_some() && moogle_store_steam::ensure_installation_idle(&root).ok() != steam {
            return Err("Steam changed the installation metadata; no files were changed".into());
        }
        remove_previous(&root, InstallerScope::ExternalTools, mode, &job)?;
        let (managed, _, _) =
            inspect_managed(&root, executable_relative(mode), assets_relative(mode))?;
        let changes = stage_release(mode, &root, &payload, staging.path(), managed, &job)?;
        install_staged_files(
            &root,
            staging.path(),
            changes,
            InstallerScope::ExternalTools,
            &job,
        )?;
        let previous_roms = existing_config.and_then(|value| value.rom_directory);
        let installation = InstallationConfig {
            mode,
            root: display_path(&root),
            version: release.version,
            executable_size,
            executable_sha256,
            rom_directory: previous_roms,
        };
        let mut config = load_config(&app)?;
        config.active_installation = Some(installation.clone());
        save_config(&app, &config)?;
        status_for(&app, installation, true)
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
            if let Some(mut legacy) =
                FileInstaller::open_existing(&image).map_err(|error| error.to_string())?
            {
                legacy
                    .recover(&mut |event| job.event(event))
                    .map_err(|error| error.to_string())?;
                for transaction in legacy
                    .transactions()
                    .map_err(|error| error.to_string())?
                    .into_iter()
                    .rev()
                {
                    if transaction.state() == TransactionState::Committed
                        && transaction
                            .entries
                            .iter()
                            .any(|entry| entry.destination.as_path() == Path::new(LEGACY_TARGET))
                    {
                        legacy
                            .rollback(transaction.id, &mut |event| job.event(event))
                            .map_err(|error| error.to_string())?;
                    }
                }
            }
        }
        config.active_installation = None;
        save_config(&app, &config)?;
        Ok(empty_status())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn launch_khmelonmix(app: tauri::AppHandle, game: String) -> Result<()> {
    if app.state::<Jobs>().busy() || app.state::<crate::play::Jobs>().busy() {
        return Err("Wait for the active installation to finish".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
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
        let rom = match game.as_str() {
            "days" => roms.days,
            "recoded" => roms.recoded,
            _ => return Err("Unknown Nintendo DS game".into()),
        }
        .ok_or("The selected ROM is not available")?;
        let root = installation_root(installation.mode, Path::new(&installation.root))?;
        let executable = tool_executable(installation.mode, &root)?;
        let working_directory = executable
            .parent()
            .ok_or("Invalid KHMelonMix executable path")?;
        std::process::Command::new(&executable)
            .current_dir(working_directory)
            .arg("-f")
            .arg(rom.path)
            .spawn()
            .map_err(|error| error.to_string())?;
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}
