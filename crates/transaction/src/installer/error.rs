//! What can go wrong while installing.

use crate::StagedBuildError;
use moogle_domain::TransactionId;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("installation I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid recovery journal: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Build(#[from] StagedBuildError),
    #[error("unsafe or unsupported installation path: {0}")]
    UnsafePath(PathBuf),
    #[error("file is missing, modified, or failed verification: {0}")]
    Changed(PathBuf),
    #[error("another installer is using this installation")]
    Busy,
    #[error("restore or recover transaction {0} before applying another profile")]
    Pending(TransactionId),
    #[error("installation operation cancelled safely")]
    Cancelled,
    #[error("installation resource limit exceeded")]
    Limit,
    #[error("insufficient disk space: need {required} bytes, available {available}")]
    Space { required: u64, available: u64 },
    #[error("invalid transaction: {0}")]
    Invalid(&'static str),
    #[error("transaction {id} needs recovery: {cause}; rollback failed: {recovery}")]
    RecoveryRequired {
        id: TransactionId,
        cause: String,
        recovery: String,
    },
}

impl InstallError {
    /// Something failed, and undoing it failed too.
    pub(super) fn recovery_required(id: TransactionId, cause: &Self, recovery: &Self) -> Self {
        Self::RecoveryRequired {
            id,
            cause: cause.to_string(),
            recovery: recovery.to_string(),
        }
    }
}
