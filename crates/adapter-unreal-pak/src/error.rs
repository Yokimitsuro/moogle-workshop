//! Why a mod could not be installed.

use moogle_transaction::InstallError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Unreal PAK adapter I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Install(#[from] InstallError),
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

pub(crate) type Result<T> = std::result::Result<T, Error>;
