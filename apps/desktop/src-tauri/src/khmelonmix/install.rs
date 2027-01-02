use moogle_domain::{Digest, InstallPath, PatchPlan, TransactionId};
use moogle_external_tools::khmelonmix as tool;
use moogle_transaction::{
    FileInstaller, InstallerScope, StagedBuild, StagedChange, TransactionState,
};
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use super::assets::MAX_ASSET_BYTES;
use super::jobs::Job;
use super::legacy::installer_identity;
use super::paths::{COLLECTION_EXECUTABLE, COLLECTION_ROMS_MARKER, digest_file};
use super::{InstallMode, Result};

fn write_staged(staging: &Path, relative: &str, bytes: &[u8]) -> Result<Digest> {
    let destination = staging.join(relative);
    let parent = destination.parent().ok_or("Invalid staged path")?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut file = File::create(&destination).map_err(|error| error.to_string())?;
    file.write_all(bytes).map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    Ok(Digest::new(Sha256::digest(bytes).into()))
}

pub(super) fn add_staged_change(
    changes: &mut Vec<StagedChange>,
    root: &Path,
    staging: &Path,
    destination: &str,
    source: &str,
    bytes: &[u8],
) -> Result<()> {
    let new_digest = write_staged(staging, source, bytes)?;
    let destination = InstallPath::new(destination).map_err(|error| error.to_string())?;
    let original_digest = original_digest(root, &destination, 512 * 1024 * 1024)?;
    changes.push(StagedChange {
        destination,
        staged_path: InstallPath::new(source).map_err(|error| error.to_string())?,
        new_digest,
        original_digest,
    });
    Ok(())
}

pub(super) fn stage_release(
    mode: InstallMode,
    root: &Path,
    payload: &tool::Payload,
    staging: &Path,
    managed: bool,
    job: &Job,
) -> Result<Vec<StagedChange>> {
    let mut changes = Vec::new();
    match mode {
        InstallMode::Standalone => {
            for (name, bytes) in payload.files() {
                add_staged_change(&mut changes, root, staging, name, name, bytes)?;
            }
        }
        InstallMode::Collection => {
            let launcher = payload
                .file(tool::COLLECTION_LAUNCHER_NAME)
                .ok_or("Verified archive is missing the collection launcher")?;
            if !managed {
                let original_path = root.join(tool::COLLECTION_LAUNCHER_NAME);
                let metadata = std::fs::symlink_metadata(&original_path)
                    .map_err(|_| "The original collection launcher was not found")?;
                if !metadata.is_file()
                    || metadata.file_type().is_symlink()
                    || metadata.len() > 128 * 1024 * 1024
                {
                    return Err(
                        "The original collection launcher is not a safe regular file".into(),
                    );
                }
                let mut original = Vec::with_capacity(metadata.len() as usize);
                File::open(&original_path)
                    .map_err(|error| error.to_string())?
                    .take(128 * 1024 * 1024 + 1)
                    .read_to_end(&mut original)
                    .map_err(|error| error.to_string())?;
                add_staged_change(
                    &mut changes,
                    root,
                    staging,
                    "KINGDOM HEARTS HD 1.5+2.5 Launcher backup.exe",
                    "original-launcher.exe",
                    &original,
                )?;
            }
            add_staged_change(
                &mut changes,
                root,
                staging,
                tool::COLLECTION_LAUNCHER_NAME,
                "collection-launcher.exe",
                launcher,
            )?;
            add_staged_change(
                &mut changes,
                root,
                staging,
                COLLECTION_EXECUTABLE,
                "Image/melon/MelonMix.exe",
                payload.program(),
            )?;
            add_staged_change(
                &mut changes,
                root,
                staging,
                COLLECTION_ROMS_MARKER,
                "Image/melon/roms/DELETE_ME",
                payload
                    .file("roms/DELETE_ME")
                    .ok_or("Verified archive is missing the ROM folder marker")?,
            )?;
        }
    }
    if !job.report("staging", changes.len() as u64, changes.len() as u64) {
        return Err("KHMelonMix installation cancelled".into());
    }
    Ok(changes)
}

/// Puts back what earlier operations in this scope replaced, newest first.
/// Files that did not come from Moogle Workshop are never touched.
pub(super) fn restore_scope(root: &Path, scope: InstallerScope, job: &Job) -> Result<()> {
    let Some(mut installer) =
        FileInstaller::open_existing_scoped(root, scope).map_err(|error| error.to_string())?
    else {
        return Ok(());
    };
    for transaction in committed_transactions(&installer)?.into_iter().rev() {
        installer
            .rollback(transaction, &mut |event| job.event(event))
            .map_err(|error| error.to_string())?;
    }
    // The copies that stay do no harm, but they can be very large.
    let _ = installer.prune_rolled_back();
    Ok(())
}

/// Only KHMelonMix uses these scopes, so all of their operations are its own.
fn committed_transactions(installer: &FileInstaller) -> Result<Vec<TransactionId>> {
    Ok(installer
        .transactions()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|transaction| transaction.state() == TransactionState::Committed)
        .map(|transaction| transaction.id)
        .collect())
}

/// The installer accepts one committed operation per scope, so an update or a
/// second installation first takes out the previous one.
pub(super) fn remove_previous(root: &Path, scope: InstallerScope, job: &Job) -> Result<bool> {
    let installed = match FileInstaller::open_existing_scoped(root, scope)
        .map_err(|error| error.to_string())?
    {
        Some(installer) => !committed_transactions(&installer)?.is_empty(),
        None => false,
    };
    if installed {
        job.begin_replacing()?;
        restore_scope(root, scope, job)?;
    }
    Ok(installed)
}

/// Assets can take minutes to stage, so the previous ones stay in place until
/// the new ones are ready. Their originals are only known after that.
pub(super) fn replace_assets(
    root: &Path,
    staging: &Path,
    mut changes: Vec<StagedChange>,
    job: &Job,
) -> Result<TransactionId> {
    let scope = InstallerScope::ExternalAssets;
    check_space(root, staging, &changes)?;
    if remove_previous(root, scope, job)? {
        for change in &mut changes {
            change.original_digest = original_digest(root, &change.destination, MAX_ASSET_BYTES)?;
        }
    }
    install_staged_files(root, staging, changes, scope, job)
}

/// The previous files only go when the new ones fit. They leave their own space.
fn check_space(root: &Path, staging: &Path, changes: &[StagedChange]) -> Result<()> {
    let size = |path: PathBuf| std::fs::metadata(path).map_or(0, |file| file.len());
    let (mut new, mut old) = (0, 0);
    for change in changes {
        new += size(staging.join(change.staged_path.as_path()));
        old += size(root.join(change.destination.as_path()));
    }
    let free = fs2::available_space(root).map_err(|error| error.to_string())?;
    if free.saturating_add(old) < new {
        return Err("Not enough free space for the files of KHMelonMix".into());
    }
    Ok(())
}

pub(super) fn original_digest(
    root: &Path,
    destination: &InstallPath,
    limit: u64,
) -> Result<Option<Digest>> {
    let target = root.join(destination.as_path());
    if target.try_exists().map_err(|error| error.to_string())? {
        digest_file(&target, limit).map(Some)
    } else {
        Ok(None)
    }
}

pub(super) fn install_staged_files(
    root: &Path,
    staging: &Path,
    changes: Vec<StagedChange>,
    scope: InstallerScope,
    job: &Job,
) -> Result<TransactionId> {
    let mut installer = match FileInstaller::open_existing_scoped(root, scope)
        .map_err(|error| error.to_string())?
    {
        Some(installer) => installer,
        None => FileInstaller::open_scoped(root, installer_identity(root)?, scope)
            .map_err(|error| error.to_string())?,
    };
    let plan = PatchPlan::new(installer.installation_id(), Vec::new())
        .map_err(|error| error.to_string())?;
    let build = StagedBuild {
        plan_id: plan.id(),
        staging_root: staging.to_path_buf(),
        changes,
    };
    installer
        .install(
            &plan,
            &build,
            |snapshot| {
                for change in &snapshot.changes {
                    let candidate = snapshot.staging_root.join(change.staged_path.as_path());
                    let digest = digest_file(&candidate, MAX_ASSET_BYTES).map_err(|_| {
                        moogle_transaction::InstallError::Invalid("invalid KHMelonMix snapshot")
                    })?;
                    if digest != change.new_digest {
                        return Err(moogle_transaction::InstallError::Invalid(
                            "KHMelonMix snapshot digest differs",
                        ));
                    }
                }
                Ok(())
            },
            &mut |event| job.event(event),
        )
        .map_err(|error| error.to_string())
}

pub(super) fn recover_incomplete(root: &Path, job: &Job) -> Result<()> {
    for scope in [
        InstallerScope::Profiles,
        InstallerScope::ExternalTools,
        InstallerScope::ExternalAssets,
    ] {
        if let Some(mut installer) =
            FileInstaller::open_existing_scoped(root, scope).map_err(|error| error.to_string())?
        {
            installer
                .recover(&mut |event| job.event(event))
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}
