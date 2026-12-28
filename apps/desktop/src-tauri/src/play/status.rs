use moogle_domain::TransactionId;
use moogle_transaction::{FileInstaller, TransactionState};
use serde::Serialize;
use std::path::Path;

use super::Result;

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
    let Some(installer) = FileInstaller::open_existing(root).map_err(|e| e.to_string())? else {
        return Ok(Status {
            transactions: vec![],
        });
    };
    let transactions = installer
        .transactions()
        .map_err(|e| e.to_string())?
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
    Ok(Status { transactions })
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
