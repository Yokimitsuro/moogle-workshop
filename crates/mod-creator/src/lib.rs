//! Makes a mod from a folder of the person. It only reads that folder, except to add and remove the
//! folders of the options. It can also make one from the files of a release of GitHub.
//!
//! The mods made here replace whole files of one game. For the Unreal games, they go in a new PAK.

mod contents;
mod details;
mod error;
mod folder;
mod game;
mod icon;
mod mod_folder;
mod options;
mod package;
mod place;
mod published;
mod release;
mod review;
#[cfg(test)]
mod tests;

pub use details::ModDetails;
pub use error::Error;
pub use game::GameFiles;
pub use icon::{ModIcon, read_icon};
pub use mod_folder::{SavedFolder, create_folder};
pub use options::{add_option, remove_option};
pub use package::create;
pub use published::{
    ChosenFile, PublishedFile, PublishedFiles, create_for_release, published_files,
};
pub use review::{FolderReview, OptionReview, PartReview, review};

/// Receives the stage, what is done and the total. The work stops when it returns `false`.
pub type Progress<'a> = &'a dyn Fn(&str, u64, u64) -> bool;
