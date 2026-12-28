//! Downloads KHMelonMix and installs or updates it.

use moogle_external_tools::khmelonmix as tool;
use moogle_transaction::InstallerScope;
use sha2::{Digest as _, Sha256};
use std::path::Path;
use tauri::Manager;

use super::config::{InstallationConfig, load_config, save_config};
use super::install::{install_staged_files, recover_incomplete, remove_previous, stage_release};
use super::jobs::Job;
use super::legacy::migrate_legacy_transactions;
use super::paths::{assets_relative, executable_relative, image_root, installation_root};
use super::release::{ReleaseArtifact, latest_release, pinned_release};
use super::status::{Status, inspect_managed, status_for};
use super::{InstallMode, Result};
use crate::downloads::pinned;
use crate::host::display_path;

pub(super) fn install(
    app: &tauri::AppHandle,
    job: &Job,
    mode: InstallMode,
    root: &Path,
    confirmed_replacement: bool,
) -> Result<Status> {
    let root = installation_root(mode, root)?;
    let previous = load_config(app)?.active_installation;
    let is_update = previous.as_ref().is_some_and(|installation| {
        installation.mode == mode && installation.root == display_path(&root)
    });
    check_folder(mode, &root, is_update)?;
    recover_incomplete(&root, job)?;
    migrate_legacy_transactions(&root, mode)?;
    let steam = match mode {
        InstallMode::Collection => Some(moogle_store_steam::ensure_installation_idle(&root)?),
        InstallMode::Standalone => None,
    };
    if !is_update && !confirmed_replacement && replaces_a_file(mode, &root)? {
        return Err("Confirm the recoverable replacement before installing KHMelonMix".into());
    }

    let release = latest_release().unwrap_or_else(|_| pinned_release());
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("khmelonmix")
        .join(&release.version);
    let payload = download(&release, &cache, job)?;
    let staging = tempfile::TempDir::new_in(&cache).map_err(|error| error.to_string())?;

    // The download can take a while, so it looks again.
    crate::play::require_stopped_clients(&root)?;
    if steam.is_some() && moogle_store_steam::ensure_installation_idle(&root).ok() != steam {
        return Err("Steam changed the installation metadata; no files were changed".into());
    }
    let scope = InstallerScope::ExternalTools;
    remove_previous(&root, scope, mode, job)?;
    let managed = is_managed(mode, &root)?;
    let changes = stage_release(mode, &root, &payload, staging.path(), managed, job)?;
    install_staged_files(&root, staging.path(), changes, scope, job)?;

    let installation = InstallationConfig {
        mode,
        root: display_path(&root),
        version: release.version,
        executable_size: payload.executable().len() as u64,
        executable_sha256: format!("{:x}", Sha256::digest(payload.executable())),
        rom_directory: previous.and_then(|installation| installation.rom_directory),
    };
    let mut config = load_config(app)?;
    config.active_installation = Some(installation.clone());
    save_config(app, &config)?;
    status_for(app, installation, true)
}

/// A new separate installation needs an empty folder. In the collection, nothing can be open.
fn check_folder(mode: InstallMode, root: &Path, is_update: bool) -> Result<()> {
    match mode {
        InstallMode::Collection => {
            image_root(root)?;
            crate::play::require_stopped_clients(root)
        }
        InstallMode::Standalone if is_update => Ok(()),
        InstallMode::Standalone => {
            let mut files = std::fs::read_dir(root).map_err(|error| error.to_string())?;
            match files.next() {
                None => Ok(()),
                Some(Ok(_)) => Err("Choose an empty folder for the standalone installation".into()),
                Some(Err(error)) => Err(error.to_string()),
            }
        }
    }
}

fn is_managed(mode: InstallMode, root: &Path) -> Result<bool> {
    let (managed, _, _) = inspect_managed(root, executable_relative(mode), assets_relative(mode))?;
    Ok(managed)
}

/// Whether a file that is not ours has the name of the program.
fn replaces_a_file(mode: InstallMode, root: &Path) -> Result<bool> {
    let program = root.join(match mode {
        InstallMode::Collection => tool::COLLECTION_LAUNCHER_NAME,
        InstallMode::Standalone => tool::EXECUTABLE_NAME,
    });
    let exists = program.try_exists().map_err(|error| error.to_string())?;
    Ok(!is_managed(mode, root)? && exists)
}

fn download(release: &ReleaseArtifact, cache: &Path, job: &Job) -> Result<tool::WindowsPayload> {
    let archive = pinned::load(
        &pinned::Spec {
            url: &release.url,
            size: release.size,
            sha256: &release.sha256,
            cache_name: "windows-x86_64.zip",
            label: "KHMelonMix",
        },
        cache,
        &mut |completed, total| job.report("downloading", completed, total),
    )?;
    if !job.report("validating", 0, archive.len() as u64) {
        return Err("KHMelonMix installation cancelled".into());
    }
    if release.version == tool::VERSION
        && release.size == tool::WINDOWS_X86_64_ARCHIVE_SIZE
        && release.sha256 == tool::WINDOWS_X86_64_ARCHIVE_SHA256
    {
        tool::decode_windows_x86_64(&archive)
    } else {
        tool::decode_verified_windows_release(&archive, release.size, &release.sha256)
    }
    .map_err(|error| error.to_string())
}
