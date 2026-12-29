//! Makes a mod from a folder of the person. It only reads that folder.
//!
//! The mods made here replace whole files of one game.

mod details;
mod error;
mod folder;
mod game;
mod icon;
mod package;
mod place;
mod review;
#[cfg(test)]
mod tests;

pub use details::ModDetails;
pub use error::Error;
pub use game::GameFiles;
pub use icon::{ModIcon, read_icon};
pub use package::create;
pub use review::{FolderReview, review};

/// Receives the stage, what is done and the total. The work stops when it returns `false`.
pub type Progress<'a> = &'a dyn Fn(&str, u64, u64) -> bool;
