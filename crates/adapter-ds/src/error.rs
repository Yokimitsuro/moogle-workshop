//! Why a copy of the ROM could not be made.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Nintendo DS adapter I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("the ROM is damaged: {0}")]
    Damaged(&'static str),
    #[error("your ROM does not have the file '{0}' that a mod changes")]
    MissingFile(String),
    #[error("this game cannot use '{0}'")]
    Unsupported(String),
    #[error("the mods of this profile do not fit in the game")]
    Full,
    #[error("Nintendo DS preparation cancelled")]
    Cancelled,
    #[error("not enough free space: need {required} bytes; available {available}")]
    Space { required: u64, available: u64 },
    #[error("a mod could not be read: {0}")]
    Content(String),
}

pub(crate) type Result<T> = std::result::Result<T, Error>;
