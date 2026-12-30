//! Why a mod could not be installed.

use moogle_adapter_api::Failure;
use moogle_formats_mom_bundle::Error as KeyError;
use moogle_transaction::InstallError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Port adapter I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error("game executable validation failed: {0}")]
    Executable(String),
    #[error("this game cannot use '{0}'")]
    Unsupported(String),
    #[error("Port installation is invalid: {0}")]
    Invalid(&'static str),
    #[error("Port installation or prepared content changed")]
    Changed,
    /// Somebody changed the folder of a mod, and that work must not be lost.
    #[error(
        "You changed the folder '{0}' of the game. Move your changes to a folder of your own, delete that one and play again."
    )]
    Edited(String),
    #[error("the files of the game need their key")]
    NeedsKey,
    #[error(transparent)]
    Key(KeyError),
    #[error("another window is changing the mods of this game")]
    Busy,
    #[error("Port preparation cancelled")]
    Cancelled,
    #[error("not enough free space: need {required} bytes; available {available}")]
    Space { required: u64, available: u64 },
}

pub(crate) type Result<T> = std::result::Result<T, Error>;

impl From<Failure<Error>> for Error {
    fn from(failure: Failure<Error>) -> Self {
        match failure {
            Failure::Task(error) => error,
            Failure::Cancelled => Self::Cancelled,
        }
    }
}
