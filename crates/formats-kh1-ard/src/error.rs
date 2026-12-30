use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ArdResourceError {
    #[error("invalid or unsupported KH1 ARD: {0}")]
    Invalid(&'static str),
    #[error("invalid KH1 ARD resource patch: {0}")]
    Patch(String),
    #[error("KH1 ARD resource limit exceeded")]
    Limit,
    #[error("KH1 ARD resource patch cancelled")]
    Cancelled,
}
