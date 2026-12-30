//! Why a mod could not be installed.

use moogle_formats_unreal_pak::Error as PakError;
use moogle_transaction::InstallError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Unreal PAK adapter I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error(transparent)]
    Pak(PakError),
    #[error("game executable validation failed: {0}")]
    Executable(String),
    #[error("Unreal PAK target is not supported: {0}")]
    Unsupported(String),
    #[error("Unreal PAK installation is invalid: {0}")]
    Invalid(&'static str),
    #[error("Unreal PAK installation or staged content changed")]
    Changed,
    #[error("Unreal PAK staging cancelled")]
    Cancelled,
    #[error("not enough staging space: need {required} bytes; available {available}")]
    Space { required: u64, available: u64 },
}

impl From<PakError> for Error {
    fn from(error: PakError) -> Self {
        match error {
            PakError::Io(error) => Self::Io(error),
            PakError::Cancelled => Self::Cancelled,
            error => Self::Pak(error),
        }
    }
}

pub(crate) type Result<T> = std::result::Result<T, Error>;
