use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SavesError {
    #[error("the saves could not be changed in {path}: {error}")]
    File { path: PathBuf, error: io::Error },
    /// Nothing is changed, because the saves of the player could be lost.
    #[error("the copy of your saves is not complete: {0}")]
    Damaged(PathBuf),
    #[error("the saves of a profile are still in the game")]
    Playing,
    #[error("the save is a link to another file: {0}")]
    Link(PathBuf),
    #[error("the notes about the saves cannot be read: {0}")]
    Notes(#[from] serde_json::Error),
}

/// Says which file an error is about.
pub(crate) trait At<T> {
    fn at(self, path: &Path) -> Result<T, SavesError>;
}

impl<T> At<T> for io::Result<T> {
    fn at(self, path: &Path) -> Result<T, SavesError> {
        self.map_err(|error| SavesError::File {
            path: path.to_owned(),
            error,
        })
    }
}
