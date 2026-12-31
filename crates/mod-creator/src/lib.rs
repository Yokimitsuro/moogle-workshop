//! Makes a mod from a folder of the person. It only reads that folder, except to add the folder of
//! a new option.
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
mod release;
mod review;
#[cfg(test)]
mod tests;

pub use details::ModDetails;
pub use error::Error;
pub use game::GameFiles;
pub use icon::{ModIcon, read_icon};
pub use mod_folder::{SavedFolder, create_folder};
pub use options::add_option;
pub use package::create;
pub use review::{FolderReview, OptionReview, PartReview, review};

/// Receives the stage, what is done and the total. The work stops when it returns `false`.
pub type Progress<'a> = &'a dyn Fn(&str, u64, u64) -> bool;
