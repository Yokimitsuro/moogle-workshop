use moogle_domain::Digest;
use moogle_external_tools::khmelonmix as tool;
use moogle_transaction::{FileInstaller, InstallerScope, TransactionState};
use serde::Serialize;
use std::path::{Path, PathBuf};

use super::config::{InstallationConfig, load_config};
use super::legacy::LEGACY_TARGET;
use super::paths::{
    assets_relative, digest_file, executable_relative, image_root, installation_root,
    tool_executable,
};
use super::{InstallMode, Result};
use crate::host::display_path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    supported: bool,
    configured: bool,
    installation_mode: Option<InstallMode>,
    version: String,
    installation_root: String,
    executable_path: String,
    pub(super) installed: bool,
    managed: bool,
    needs_replacement_confirmation: bool,
    pub(super) rom_directory: Option<String>,
    days_available: bool,
    recoded_available: bool,
    assets_installed: bool,
    issue: Option<String>,
}

pub(super) fn inspect_managed(
    root: &Path,
    executable: &str,
    assets: &str,
) -> Result<(bool, bool, Option<String>)> {
    let mut managed = false;
    let mut assets_installed = false;
    let mut issue = None;
    for scope in [
        InstallerScope::ExternalTools,
        InstallerScope::ExternalAssets,
        InstallerScope::Profiles,
    ] {
        if let Some(installer) =
            FileInstaller::open_existing_scoped(root, scope).map_err(|error| error.to_string())?
        {
            for transaction in installer
                .transactions()
                .map_err(|error| error.to_string())?
            {
                let targets_tool = transaction
                    .entries
                    .iter()
                    .any(|entry| entry.destination.as_path() == Path::new(executable));
                let targets_assets = transaction
                    .entries
                    .iter()
                    .any(|entry| entry.destination.as_path().starts_with(Path::new(assets)));
                if transaction.state() == TransactionState::Committed {
                    managed |= targets_tool;
                    assets_installed |= targets_assets;
                } else if transaction.state() != TransactionState::RolledBack
                    && (targets_tool || targets_assets)
                {
                    issue = Some("An interrupted KHMelonMix operation must be recovered".into());
                }
            }
        }
    }
    Ok((managed, assets_installed, issue))
}

pub(super) fn empty_status() -> Status {
    Status {
        supported: cfg!(all(target_os = "windows", target_arch = "x86_64")),
        configured: false,
        installation_mode: None,
        version: tool::VERSION.into(),
        installation_root: String::new(),
        executable_path: String::new(),
        installed: false,
        managed: false,
        needs_replacement_confirmation: false,
        rom_directory: None,
        days_available: false,
        recoded_available: false,
        assets_installed: false,
        issue: None,
    }
}

/// Explains why a configured program cannot be used, before any ROM problem:
/// without the program, a missing ROM folder is usually only a consequence.
pub(super) fn executable_issue(
    configured: bool,
    present: bool,
    valid: bool,
    executable: &Path,
) -> Option<String> {
    if present && !valid {
        return Some(if configured {
            "A different file already exists at the KHMelonMix destination".into()
        } else {
            "Another MelonMix.exe was already in the game".into()
        });
    }
    if configured && !present {
        let folder = executable.parent().unwrap_or(executable);
        return Some(format!(
            "KHMelonMix is missing from '{}'",
            display_path(folder)
        ));
    }
    None
}

pub(super) fn status_for(
    app: &tauri::AppHandle,
    installation: InstallationConfig,
    configured: bool,
) -> Result<Status> {
    let root = match installation_root(installation.mode, Path::new(&installation.root)) {
        Ok(root) => root,
        // The whole folder is gone. Report it as a new installation, so the
        // player can put it back or install the program somewhere else.
        Err(_) if configured => {
            let executable =
                Path::new(&installation.root).join(executable_relative(installation.mode));
            return Ok(Status {
                version: installation.version,
                issue: executable_issue(true, false, false, &executable),
                ..empty_status()
            });
        }
        Err(error) => return Err(error),
    };
    if installation.mode == InstallMode::Collection {
        let _ = image_root(&root)?;
    }
    let executable = tool_executable(installation.mode, &root)?;
    let executable_metadata = std::fs::symlink_metadata(&executable).ok();
    let executable_digest = executable_metadata
        .as_ref()
        .filter(|metadata| {
            metadata.is_file()
                && !metadata.file_type().is_symlink()
                && metadata.len() == installation.executable_size
        })
        .map(|_| digest_file(&executable, installation.executable_size))
        .transpose()?;
    let expected: Digest = installation
        .executable_sha256
        .parse()
        .map_err(|error| format!("Invalid stored release digest: {error}"))?;
    let executable_valid = executable_digest == Some(expected);

    let (mut managed, assets_installed, mut issue) = inspect_managed(
        &root,
        executable_relative(installation.mode),
        assets_relative(installation.mode),
    )?;
    if installation.mode == InstallMode::Collection {
        let image = image_root(&root)?;
        let (legacy_managed, _, legacy_issue) =
            inspect_managed(&image, LEGACY_TARGET, "melon/assets")?;
        managed |= legacy_managed;
        issue = issue.or(legacy_issue);
    }
    // An old executable alone does not prove a complete setup, so it is set up again.
    let installed = configured && executable_valid && managed;
    issue = issue.or_else(|| {
        executable_issue(
            configured,
            executable_metadata.is_some(),
            executable_valid,
            &executable,
        )
    });

    let legacy_rom = load_config(app)?
        .rom_directories
        .get(&display_path(&root))
        .cloned();
    let selected_roms = installation.rom_directory.or(legacy_rom).map(PathBuf::from);
    let inspected = selected_roms
        .as_deref()
        .map(tool::inspect_rom_directory)
        .transpose();
    let (rom_directory, days_available, recoded_available) = match inspected {
        Ok(Some(roms)) => (
            Some(display_path(&roms.path)),
            roms.days.is_some(),
            roms.recoded.is_some(),
        ),
        Ok(None) => (None, false, false),
        Err(error) => {
            // The ROM folder can only be chosen once the program is installed.
            if installed {
                issue.get_or_insert_with(|| error.to_string());
            }
            (selected_roms.as_deref().map(display_path), false, false)
        }
    };

    let replacement_target = match installation.mode {
        InstallMode::Collection => root.join(tool::COLLECTION_LAUNCHER_NAME),
        InstallMode::Standalone => executable.clone(),
    };
    Ok(Status {
        supported: cfg!(all(target_os = "windows", target_arch = "x86_64")),
        configured,
        installation_mode: Some(installation.mode),
        version: installation.version,
        installation_root: display_path(&root),
        executable_path: display_path(&executable),
        installed,
        managed,
        needs_replacement_confirmation: !configured
            && replacement_target
                .try_exists()
                .map_err(|error| error.to_string())?,
        rom_directory,
        days_available,
        recoded_available,
        assets_installed,
        issue,
    })
}
