//! Everything that can go wrong with a PAK file.

use std::io;
use thiserror::Error;

pub(crate) type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("this is not a key")]
    NotAKey,
    #[error("the files of the game need their key")]
    NeedsKey,
    #[error("this is not the key of the game")]
    WrongKey,
    #[error("the PAK file is damaged: {0}")]
    Damaged(&'static str),
    #[error("this kind of PAK file is not known: {0}")]
    Unsupported(String),
    #[error("a file changed while it was read")]
    Changed,
    #[error("cancelled")]
    Cancelled,
    #[error(transparent)]
    Io(#[from] io::Error),
}
