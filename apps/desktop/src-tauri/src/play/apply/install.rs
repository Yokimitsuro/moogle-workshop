//! The steps that are the same for all the games.

use moogle_domain::{Digest, InstallationId, TransactionId};
use moogle_transaction::{
    FileInstaller, InstallControl, InstallEvent, InstallerScope, SharedFiles, StagedBuild,
    TransactionState,
};
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use std::path::Path;

use super::{BeforeWrite, Request};
use crate::play::jobs::Job;
use crate::play::restore::{estimated_install_work, restore_for_job};
use crate::play::status::installed;
use crate::play::{Explain, Result};

pub(super) const PROFILES: InstallerScope = InstallerScope::Profiles;

/// The identity of the game folder. It is new the first time.
pub(super) fn installation_id(root: &Path) -> Result<InstallationId> {
    let Some(installer) = FileInstaller::open_existing(root).explain()? else {
        return Ok(InstallationId::new());
    };
    let is_finished = |state| {
        matches!(
            state,
            TransactionState::Committed | TransactionState::RolledBack
        )
    };
    let transactions = installer.transactions().explain()?;
    if !transactions
        .iter()
        .all(|journal| is_finished(journal.state()))
    {
        return Err(
            "An interrupted installation needs recovery in Settings before playing.".into(),
        );
    }
    Ok(installer.installation_id())
}

/// Two profiles with the same key put the same files in the game.
pub(super) fn key_of(content: &impl Serialize) -> Result<Digest> {
    let content = serde_json::to_vec(content).explain()?;
    Ok(Digest::new(Sha256::digest(content).into()))
}

/// The transaction of the installed profile, if it is the one with this key.
pub(super) fn find_installed(
    root: &Path,
    scope: InstallerScope,
    key: Digest,
) -> Result<Option<(FileInstaller, TransactionId)>> {
    let Some(installer) = FileInstaller::open_existing_scoped(root, scope).explain()? else {
        return Ok(None);
    };
    let mut installed = installer.transactions().explain()?;
    installed.retain(|journal| journal.state() == TransactionState::Committed);
    match installed.as_slice() {
        [journal] if journal.selection_key == Some(key) => {
            let id = journal.id;
            Ok(Some((installer, id)))
        }
        _ => Ok(None),
    }
}

/// Fails if somebody has changed the installed files.
pub(super) fn verify(installer: &FileInstaller, id: TransactionId, job: &Job) -> Result<()> {
    let (entries, total) = installer.estimated_verify_work(id).explain()?;
    job.begin_work(entries, total);
    installer
        .verify_committed(id, &mut |event| job.event(event))
        .explain()?;
    job.report_terminal("verified");
    Ok(())
}

/// Whether the game has the profile with this key, and nothing changed its files. An update of the
/// game does, and then they are installed again.
pub(super) fn is_installed(
    request: &Request<'_>,
    scope: InstallerScope,
    key: Digest,
    shared_files: SharedFiles,
) -> Result<bool> {
    let job = request.job;
    let Some((mut installer, id)) = find_installed(request.root, scope, key)? else {
        return Ok(false);
    };
    installer.set_shared_files(shared_files);
    let (entries, total) = installer.estimated_verify_work(id).explain()?;
    job.begin_work(entries, total);
    let inspection = installer
        .inspect_committed(id, &mut |event| job.event(event))
        .explain()?;
    job.report_terminal("verified");
    Ok(inspection.intact)
}

/// The new files are always made from the original ones.
pub(super) fn restore_previous(
    request: &Request<'_>,
    scope: InstallerScope,
    before_write: &mut BeforeWrite<'_>,
) -> Result<()> {
    before_write()?;
    if !installed(request.root, scope)?.is_empty() {
        restore_for_job(request.root, &[scope], request.job)?;
        request.job.reopen_cancellation();
    }
    if !request.job.report("checking", 0, 0) {
        return Err("Installation cancelled; the game will not start.".into());
    }
    Ok(())
}

/// Puts the new files in the game. `commit` is the last step of the adapter.
pub(super) fn install<E: std::fmt::Display>(
    request: &Request<'_>,
    (scope, key): (InstallerScope, Digest),
    build: &StagedBuild,
    before_write: &mut BeforeWrite<'_>,
    commit: impl FnOnce(
        &mut dyn FnMut(InstallEvent) -> InstallControl,
    ) -> std::result::Result<TransactionId, E>,
) -> Result<()> {
    let job = request.job;
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled before game writes.".into());
    }
    before_write()?;
    let (entries, total) = estimated_install_work(request.root, build)?;
    job.begin_work(entries, total);
    let mut stopped = None;
    let committed = commit(&mut |event| {
        if matches!(event, InstallEvent::BeforeReplace(_))
            && let Err(error) = before_write()
        {
            stopped = Some(error);
            return InstallControl::Cancel;
        }
        job.event(event)
    });
    let transaction = committed.map_err(|error| match stopped {
        Some(reason) => format!("{reason} — {error}"),
        None => error.to_string(),
    })?;
    FileInstaller::open_existing_scoped(request.root, scope)
        .explain()?
        .ok_or("Committed journal missing")?
        .remember_selection(transaction, key)
        .explain()
}
