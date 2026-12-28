use moogle_adapter_pc::open_installer;
use moogle_transaction::{InstallControl, InstallEvent, StagedBuild, TransactionState};
use std::path::Path;

use super::jobs::Job;
use super::{Explain, Result};

pub(super) fn restore_originals(
    root: &Path,
    observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
) -> Result<()> {
    let Some(mut installer) = open_installer(root).explain()? else {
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

pub(super) fn restore_originals_for_job(root: &Path, job: &Job) -> Result<()> {
    let (entries, total, cancellable) = if let Some(installer) = open_installer(root).explain()? {
        let mut entries = 0_usize;
        let mut total = 0_u64;
        let mut cancellable = true;
        let mut found = false;
        for journal in installer.transactions().explain()? {
            if journal.state() == TransactionState::RolledBack {
                continue;
            }
            found = true;
            cancellable &= journal.state() == TransactionState::Committed;
            let (transaction_entries, transaction_total) =
                installer.estimated_rollback_work(journal.id).explain()?;
            entries = entries
                .checked_add(transaction_entries)
                .ok_or("Installation progress entry count overflow")?;
            total = total
                .checked_add(transaction_total)
                .ok_or("Installation progress byte count overflow")?;
        }
        (entries, total, found && cancellable)
    } else {
        (0, 0, false)
    };
    if !cancellable && job.cancellation_requested() {
        return Err("Preparation cancelled before recovery started.".into());
    }
    job.set_cancellable(cancellable);
    job.begin_work(entries, total);
    let result = restore_originals(root, &mut |event| job.event(event));
    job.end_work();
    result
}

pub(super) fn estimated_install_work(root: &Path, build: &StagedBuild) -> Result<(usize, u64)> {
    let mut total = 0_u64;
    for change in &build.changes {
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
