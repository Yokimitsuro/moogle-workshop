use moogle_domain::InstallationId;
use moogle_external_tools::khmelonmix as tool;
use moogle_transaction::{FileInstaller, InstallerScope, TransactionJournal, TransactionState};
use std::path::Path;

use super::jobs::Job;
use super::paths::{
    COLLECTION_EXECUTABLE, COLLECTION_LAUNCHER_BACKUP, COLLECTION_ROMS_MARKER, assets_relative,
    standalone_tool_path,
};
use super::{InstallMode, Result};

pub(super) const LEGACY_TARGET: &str = "melon/MelonMix.exe";

pub(super) fn legacy_transaction_scope(
    mode: InstallMode,
    transaction: &TransactionJournal,
) -> Option<InstallerScope> {
    if transaction.entries.is_empty() || transaction.state() == TransactionState::RolledBack {
        return None;
    }
    let assets = Path::new(assets_relative(mode));
    let mut targets_tool = false;
    let mut targets_assets = false;
    for entry in &transaction.entries {
        let path = entry.destination.as_path();
        if path.starts_with(assets) {
            targets_assets = true;
            continue;
        }
        let owned = match mode {
            InstallMode::Standalone => standalone_tool_path(path),
            InstallMode::Collection => {
                path == Path::new(COLLECTION_EXECUTABLE)
                    || path == Path::new(COLLECTION_ROMS_MARKER)
                    || path == Path::new(COLLECTION_LAUNCHER_BACKUP)
                    || path == Path::new(tool::COLLECTION_LAUNCHER_NAME)
            }
        };
        if !owned {
            return None;
        }
        targets_tool = true;
    }
    if targets_tool {
        Some(InstallerScope::ExternalTools)
    } else if targets_assets {
        Some(InstallerScope::ExternalAssets)
    } else {
        None
    }
}

pub(super) fn installer_identity(root: &Path) -> Result<InstallationId> {
    for scope in [
        InstallerScope::Profiles,
        InstallerScope::ExternalTools,
        InstallerScope::ExternalAssets,
    ] {
        if let Some(installer) =
            FileInstaller::open_existing_scoped(root, scope).map_err(|error| error.to_string())?
        {
            return Ok(installer.installation_id());
        }
    }
    Ok(InstallationId::new())
}

pub(super) fn migrate_legacy_transactions(root: &Path, mode: InstallMode) -> Result<()> {
    let Some(mut profiles) = FileInstaller::open_existing_scoped(root, InstallerScope::Profiles)
        .map_err(|error| error.to_string())?
    else {
        return Ok(());
    };
    let migrations = profiles
        .transactions()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter_map(|transaction| {
            legacy_transaction_scope(mode, &transaction)
                .map(|scope| (transaction.id, transaction.state(), scope))
        })
        .collect::<Vec<_>>();
    for (_, state, _) in &migrations {
        if *state != TransactionState::Committed {
            return Err(
                "An interrupted external tool operation must be recovered in Settings before playing"
                    .into(),
            );
        }
    }
    for (transaction, _, scope) in migrations {
        let mut destination = match FileInstaller::open_existing_scoped(root, scope)
            .map_err(|error| error.to_string())?
        {
            Some(installer) => installer,
            None => FileInstaller::open_scoped(root, profiles.installation_id(), scope)
                .map_err(|error| error.to_string())?,
        };
        profiles
            .transfer_transaction_to(transaction, &mut destination)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub(crate) fn migrate_legacy_collection_transactions(root: &Path) -> Result<()> {
    migrate_legacy_transactions(root, InstallMode::Collection)
}

/// Puts back the files that the first versions of the application replaced.
pub(super) fn restore_legacy(image: &Path, job: &Job) -> Result<()> {
    let Some(mut legacy) =
        FileInstaller::open_existing(image).map_err(|error| error.to_string())?
    else {
        return Ok(());
    };
    legacy
        .recover(&mut |event| job.event(event))
        .map_err(|error| error.to_string())?;
    let transactions = legacy.transactions().map_err(|error| error.to_string())?;
    for transaction in transactions.into_iter().rev() {
        let has_tool = transaction
            .entries
            .iter()
            .any(|entry| entry.destination.as_path() == Path::new(LEGACY_TARGET));
        if has_tool && transaction.state() == TransactionState::Committed {
            legacy
                .rollback(transaction.id, &mut |event| job.event(event))
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}
