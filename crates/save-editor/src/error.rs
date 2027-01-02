use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub(crate) type Result<T> = std::result::Result<T, EditError>;

#[derive(Debug, Error)]
pub enum EditError {
    #[error("the save cannot be used in {path}: {error}")]
    File { path: PathBuf, error: io::Error },
    #[error("there are no saves of these games in {0}")]
    NoSaves(PathBuf),
    #[error("these saves are locked with an account that is not in their folder")]
    OtherAccount,
    #[error("this save is not there any more")]
    NoSlot,
    #[error("this save is not the one that was shown")]
    Different,
    #[error("the game keeps its save there")]
    OwnPlace,
    #[error("this save cannot be changed")]
    NotEditable,
    #[error("this kind of file can only be read")]
    ReadOnly,
    #[error("'{0}' cannot have that value")]
    Value(String),
    #[error("these saves are of different games or versions")]
    OtherGame,
    #[error("the game needs a save of its own first")]
    SaveFirst,
    #[error("there is no free slot")]
    Full,
    #[error("the save does not fit there")]
    TooLarge,
    #[error("there is nothing to undo")]
    NothingToUndo,
    #[error("the save changed after the last edit")]
    ChangedLater,
    #[error("the copy of the save cannot be used: {0}")]
    Copy(String),
}

/// Says which file an error is about.
pub(crate) trait At<T> {
    fn at(self, path: &Path) -> Result<T>;
}

impl<T> At<T> for io::Result<T> {
    fn at(self, path: &Path) -> Result<T> {
        self.map_err(|error| EditError::File {
            path: path.to_owned(),
            error,
        })
    }
}
