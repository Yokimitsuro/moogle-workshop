use moogle_adapter_pc::lua_backend;
use moogle_adapter_ports::{Choices, DaysMods, game_at};
use moogle_product_catalog::DAYS_PORT;
use moogle_transaction::{
    FileInstaller, InstallControl, InstallEvent, InstallerScope, SharedFile, StagedBuild,
    TransactionState,
};
use std::path::Path;

use super::jobs::Job;
use super::status::SCOPES;
use super::{Explain, Result};

/// The record of the installed profile. Other programs can also write some of its files.
fn open_installer(root: &Path, scope: InstallerScope) -> Result<Option<FileInstaller>> {
    let mut installer = FileInstaller::open_existing_scoped(root, scope).explain()?;
    if let Some(installer) = &mut installer {
        let has_loose_files =
            scope == InstallerScope::Videos || game_at(root).is_some_and(|game| game != DAYS_PORT);
        installer.set_shared_files(if has_loose_files {
            moogle_adapter_ports::shared_file
        } else {
            shared_file
        });
    }
    Ok(installer)
}

/// Dream Drop Distance and 0.2 are in the same folder.
fn shared_file(path: &str) -> Option<SharedFile> {
    lua_backend::shared_file(path).or_else(|| moogle_adapter_unreal_pak::shared_file(path))
}

/// Leaves the game without the mods of a profile. `folder_mods` are the choices for the mods that
/// the player put there.
pub(super) fn take_mods_out(root: &Path, folder_mods: &Choices, job: &Job) -> Result<()> {
    if game_at(root) == Some(DAYS_PORT) {
        // They wait next to the game, so the next change of profile is quick.
        return DaysMods::at(root)
            .explain()?
            .set_aside(folder_mods)
            .explain();
    }
    restore_originals_for_job(root, job)
}

#[cfg(test)]
pub(super) fn restore_originals(
    root: &Path,
    observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
) -> Result<()> {
    let mut scopes = SCOPES.into_iter();
    scopes.try_for_each(|scope| restore(root, scope, observer))
}

fn restore(
    root: &Path,
    scope: InstallerScope,
    observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
) -> Result<()> {
    let Some(mut installer) = open_installer(root, scope)? else {
        return Ok(());
    };
    // Incomplete transactions first. Committed snapshots are restored before switching.
    installer.recover(observer).explain()?;
    for journal in installer.transactions().explain()? {
        if journal.state() == TransactionState::Committed {
            installer.rollback(journal.id, observer).explain()?;
        }
    }
    installer
        .prune_rolled_back()
        .map_err(|e| format!("Original files were restored, but recovery cleanup failed: {e}"))?;
    Ok(())
}

/// Removes everything that this application put in the game.
pub(super) fn restore_originals_for_job(root: &Path, job: &Job) -> Result<()> {
    if game_at(root) == Some(DAYS_PORT) {
        let mods = DaysMods::at(root).explain()?;
        return mods.remove(&mut |event| job.files_event(event)).explain();
    }
    restore_for_job(root, &SCOPES, job)
}

/// The same, but only for some of the things that a profile can have.
pub(super) fn restore_for_job(root: &Path, scopes: &[InstallerScope], job: &Job) -> Result<()> {
    let (mut entries, mut total) = (0_usize, 0_u64);
    let mut states = Vec::new();
    for scope in scopes {
        let Some(installer) = open_installer(root, *scope)? else {
            continue;
        };
        for journal in installer.transactions().explain()? {
            if journal.state() == TransactionState::RolledBack {
                continue;
            }
            states.push(journal.state());
            let (files, bytes) = installer.estimated_rollback_work(journal.id).explain()?;
            entries = entries
                .checked_add(files)
                .ok_or("Installation progress entry count overflow")?;
            total = total
                .checked_add(bytes)
                .ok_or("Installation progress byte count overflow")?;
        }
    }
    let is_committed = |state: &TransactionState| *state == TransactionState::Committed;
    let cancellable = !states.is_empty() && states.iter().all(is_committed);
    if !cancellable && job.cancellation_requested() {
        return Err("Preparation cancelled before recovery started.".into());
    }
    job.set_cancellable(cancellable);
    job.begin_work(entries, total);
    let mut scopes = scopes.iter();
    let result = scopes.try_for_each(|scope| restore(root, *scope, &mut |event| job.event(event)));
    job.end_work();
    result
}

pub(super) fn estimated_install_work(root: &Path, build: &StagedBuild) -> Result<(usize, u64)> {
    let mut total = 0_u64;
    for change in &build.changes {
        if change.is_already_there(&build.staging_root) {
            continue;
        }
        let source = build.staging_root.join(change.staged_path.as_path());
        let source_metadata = std::fs::symlink_metadata(&source).map_err(|error| {
            format!(
                "Could not inspect staged output '{}': {error}",
                source.display()
            )
        })?;
        if !source_metadata.is_file() || source_metadata.file_type().is_symlink() {
            return Err(format!(
                "Staged output is not a regular file: {}",
                source.display()
            ));
        }
        let new_bytes = source_metadata.len();
        let old_bytes = if change.original_digest.is_some() {
            let target = root.join(change.destination.as_path());
            let metadata = std::fs::symlink_metadata(&target).map_err(|error| {
                format!(
                    "Could not inspect installation file '{}': {error}",
                    target.display()
                )
            })?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(format!(
                    "Installation target is not a regular file: {}",
                    target.display()
                ));
            }
            metadata.len()
        } else {
            0
        };
        total = total
            .checked_add(
                new_bytes
                    .checked_mul(8)
                    .ok_or("Installation progress byte count overflow")?,
            )
            .and_then(|value| {
                old_bytes
                    .checked_mul(5)
                    .and_then(|part| value.checked_add(part))
            })
            .ok_or("Installation progress byte count overflow")?;
    }
    Ok((build.changes.len(), total))
}
