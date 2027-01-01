use moogle_adapter_ports::{DaysMods, game_at};
use moogle_domain::TransactionId;
use moogle_product_catalog::DAYS_PORT;
use moogle_transaction::{FileInstaller, InstallerScope, TransactionState};
use serde::Serialize;
use std::path::Path;

use super::{Explain, Result};

/// Where a profile can have files. The videos have their own record.
pub(super) const SCOPES: [InstallerScope; 2] = [InstallerScope::Profiles, InstallerScope::Videos];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub(super) transactions: Vec<Transaction>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Transaction {
    pub(super) id: TransactionId,
    pub(super) state: TransactionState,
    pub(super) files: Vec<String>,
}

pub fn status(root: &Path) -> Result<Status> {
    if game_at(root) == Some(DAYS_PORT) {
        return status_of_days(root);
    }
    let mut transactions = Vec::new();
    for scope in SCOPES {
        transactions.extend(installed(root, scope)?);
    }
    Ok(Status { transactions })
}

/// What a profile has in the game, without what was already taken out.
pub(super) fn installed(root: &Path, scope: InstallerScope) -> Result<Vec<Transaction>> {
    let Some(installer) = FileInstaller::open_existing_scoped(root, scope).explain()? else {
        return Ok(Vec::new());
    };
    let transactions = installer
        .transactions()
        .explain()?
        .into_iter()
        .filter(|j| j.state() != TransactionState::RolledBack)
        .map(|j| Transaction {
            id: j.id,
            state: j.state(),
            files: j
                .entries
                .iter()
                .map(|e| e.destination.as_path().to_string_lossy().into_owned())
                .collect(),
        })
        .collect();
    Ok(transactions)
}

/// This game has a folder for each mod, so there is nothing to recover.
fn status_of_days(root: &Path) -> Result<Status> {
    let files = DaysMods::at(root).explain()?.installed().explain()?;
    let installed = (!files.is_empty()).then(|| Transaction {
        id: TransactionId::new(),
        state: TransactionState::Committed,
        files,
    });
    Ok(Status {
        transactions: installed.into_iter().collect(),
    })
}

/// A recovery journal is authoritative even if the mod/profile was deleted.
pub fn ensure_launchable(root: &Path) -> Result<()> {
    if status(root)?
        .transactions
        .iter()
        .any(|t| t.state != TransactionState::Committed)
    {
        return Err(
            "Restore the interrupted installation before launching any game in this collection."
                .into(),
        );
    }
    Ok(())
}
