//! What can be wrong in a file.

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SpawnPointError {
    #[error("spawnpoint YAML exceeds the bounded size limit")]
    SourceTooLarge,
    #[error("generated spawnpoint exceeds the bounded size limit")]
    OutputTooLarge,
    #[error("invalid spawnpoint YAML: {0}")]
    InvalidSource(String),
    #[error("spawnpoint field {0} contains a non-finite number")]
    NonFinite(&'static str),
    #[error("spawnpoint compilation cancelled")]
    Cancelled,
}
