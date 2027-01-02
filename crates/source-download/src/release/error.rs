//! Why a file of a release could not be downloaded.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReleaseError {
    #[error("this repository has no published version yet")]
    NoVersion,
    #[error("unexpected answer about the last version: {0}")]
    Answer(String),
    #[error("the last version has no file '{0}'")]
    MissingFile(String),
    #[error("the last version has several files '{0}'")]
    SeveralFiles(String),
    #[error("the download has an unsafe name: {0}")]
    UnsafeName(String),
    #[error("the download is too large")]
    TooLarge,
    /// Without an account, GitHub only answers some times each hour.
    #[error("GitHub download limit reached")]
    Limit,
    #[error("GitHub answered with an error: {0}")]
    Status(u16),
    #[error("GitHub could not be reached: {0}")]
    Unreachable(String),
    #[error("the download is damaged")]
    Damaged,
    #[error("cannot write the download: {0}")]
    Io(std::io::Error),
}

impl From<std::io::Error> for ReleaseError {
    /// The error can be the one that a [`super::RemoteFile`] gave to its reader.
    fn from(error: std::io::Error) -> Self {
        error.downcast::<Self>().unwrap_or_else(Self::Io)
    }
}

impl From<reqwest::Error> for ReleaseError {
    fn from(error: reqwest::Error) -> Self {
        match error.status() {
            Some(status) => Self::Status(status.as_u16()),
            // Its address can be very long, and it says nothing to a person.
            None => Self::Unreachable(error.without_url().to_string()),
        }
    }
}
