use crate::store::MAX_LIBRARY_BYTES;
use moogle_library::LibraryError;
use std::io;
use std::path::PathBuf;
use thiserror::Error;

/// Failure while loading or atomically saving a local library.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The configured path must be absolute and end in `.json`.
    #[error("library path must be an absolute .json file path: {0}")]
    InvalidPath(PathBuf),
    /// A symbolic link was rejected to keep writes inside the application path.
    #[error("library path cannot be a symbolic link: {0}")]
    SymbolicLink(PathBuf),
    /// Serialized state exceeded its resource limit.
    #[error("library exceeds the maximum serialized size of {MAX_LIBRARY_BYTES} bytes")]
    TooLarge,
    /// The state model failed validation.
    #[error(transparent)]
    InvalidState(#[from] LibraryError),
    /// JSON was malformed or could not be serialized.
    #[error("invalid library JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A filesystem operation failed.
    #[error("library filesystem error: {0}")]
    Io(#[from] io::Error),
    /// The temporary file could not atomically replace the destination.
    #[error("could not atomically replace the library: {0}")]
    Persist(#[from] tempfile::PersistError),
}
