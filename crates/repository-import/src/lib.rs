//! Imports the mods of public repositories and ZIP files.
//!
//! A mod has a `mod.yml` with its changes, except the ones of the PC ports and Melody of Memory,
//! whose folders are enough. Nothing of a mod is run.

mod address;
mod archive;
mod error;
mod files;
mod games;
mod git;
mod identity;
mod limits;
mod manifest;
mod options;
mod package;
mod ports;
mod prepared;
mod presentation;
mod recipe;
mod release;
mod review;
mod script_review;
mod seed;
#[cfg(test)]
mod tests;
mod update;

pub use archive::inspect_legacy_archive_with_progress;
pub use error::ImportError;
pub use games::known_game;
pub use git::{import_repository, inspect_repository, inspect_repository_with_progress};
pub use identity::{NeededMod, package_id_prefix};
pub use options::RepositoryOption;
pub use ports::{Layout as PortMod, find as find_port_mod, install_path as port_install_path};
pub use prepared::{DetachedRepository, ImportProgress, PreparedRepository, RepositoryImport};
pub use recipe::{
    KnownRecipe, NewDownload, NewGroup, NewOption, NewRecipe, read_recipe, write_recipe,
};
pub use release::{ReleaseDownload, is_for_game, version_mark};
pub use review::{RepositoryDependencyReview, RepositoryReview};
pub use script_review::ScriptReview;
pub use seed::Seed;
pub use update::inspect_new_version;
