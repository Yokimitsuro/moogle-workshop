//! Why a picture could not be used.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ArtError {
    #[error("theme artwork I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("theme artwork package: {0}")]
    Package(#[from] moogle_formats_pc_package::PackageError),
    #[error("theme artwork picture: {0}")]
    Image(#[from] image::ImageError),
    #[error("theme artwork download: {0}")]
    Network(#[from] reqwest::Error),
    #[error("invalid theme artwork: {0}")]
    Invalid(&'static str),
}
pub(crate) type Result<T> = std::result::Result<T, ArtError>;
