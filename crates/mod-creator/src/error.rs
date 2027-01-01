//! Everything that can go wrong when a mod is made.

use moogle_formats_unreal_pak::Error as PakError;
use moogle_mod_package::PackageError;
use moogle_repository_import::ImportError;
use moogle_source_download::ReleaseError;
use std::io;
use thiserror::Error;

pub(crate) type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("mods of this game cannot be made here")]
    UnknownGame,
    #[error("the folder cannot be read")]
    NoFolder,
    #[error("the folder has no files for this game")]
    NoFiles,
    #[error("the folder has too many files")]
    TooManyFiles,
    #[error("the folder has several mods")]
    SeveralMods,
    #[error("'{0}' is the same PAK as another one")]
    SamePak(String),
    #[error("there is already a folder with the name of the mod")]
    FolderExists,
    #[error("the new folder would be inside the files of the mod")]
    InsideFiles,
    #[error("the name of the option '{0}' cannot be used")]
    OptionName(String),
    #[error("the name of the group '{0}' is too long")]
    GroupName(String),
    #[error("'{0}' is not a mod of GitHub")]
    NeededMod(String),
    #[error("'{0}' is too large for a release")]
    TooLargeForRelease(String),
    #[error("the game must be installed to make its mods")]
    NeedsGame,
    #[error("{0}")]
    Game(String),
    #[error("the mod needs a name and an author")]
    MissingText,
    #[error("the version is not a number")]
    Version,
    #[error("the picture cannot be used as an icon")]
    Icon,
    #[error("the mod is too large")]
    TooLarge,
    #[error("cancelled")]
    Cancelled,
    #[error("cannot read '{0}': {1}")]
    Unreadable(String, io::Error),
    #[error(transparent)]
    Place(#[from] ImportError),
    #[error(transparent)]
    Release(#[from] ReleaseError),
    #[error(transparent)]
    Pak(PakError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Toml(#[from] toml::ser::Error),
    #[error(transparent)]
    Package(#[from] PackageError),
}
