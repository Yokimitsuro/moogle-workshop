//! What can be wrong in a BAR.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum BarError {
    #[error("BAR I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid or unsupported BAR: {0}")]
    Invalid(&'static str),
    #[error("BAR resource limit exceeded")]
    Limit,
    #[error("BAR entry selector is missing, ambiguous or repeated")]
    Selector,
    #[error("BAR rebuild cancelled")]
    Cancelled,
    #[error("BAR output verification failed")]
    Verification,
}
