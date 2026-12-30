//! Programs to make mods, published by their authors on GitHub: what their `tool.yml` says, how
//! a download is unpacked, and the folder where they are installed.

mod error;
mod folder;
mod recipe;
mod record;
mod release;
mod relocate;
#[cfg(test)]
mod tests;
mod unpack;
mod update;

pub use error::ToolError;
pub use folder::ToolFolder;
pub use recipe::{Build, MAX_RECIPE_BYTES, Recipe, System};
pub use record::InstalledTool;
pub use release::{MAX_DOWNLOAD_BYTES, Release, ReleaseFile};
pub use relocate::{Progress, Relocation};
pub use unpack::{Unpacked, unpack};
