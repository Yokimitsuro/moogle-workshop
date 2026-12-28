//! What can be wrong in an ARC.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ArcError {
    #[error("BBS ARC I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid or unsupported BBS ARC: {0}")]
    Invalid(&'static str),
    #[error("BBS ARC resource limit exceeded")]
    Limit,
    #[error("BBS ARC entry name is missing, ambiguous, repeated or linked")]
    Selector,
    #[error("BBS ARC rebuild cancelled")]
    Cancelled,
    #[error("BBS ARC output verification failed")]
    Verification,
}
