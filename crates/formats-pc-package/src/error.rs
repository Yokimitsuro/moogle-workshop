//! What can be wrong in a package.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PackageError {
    #[error("PC package I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid or unsupported PC package: {0}")]
    Invalid(&'static str),
    #[error("PC package resource limit exceeded")]
    Limit,
    #[error("PC package operation cancelled")]
    Cancelled,
    #[error("PC package content verification failed")]
    Verification,
    #[error("PC package target is missing, ambiguous or repeated")]
    Target,
}

pub(crate) type Result<T> = std::result::Result<T, PackageError>;
