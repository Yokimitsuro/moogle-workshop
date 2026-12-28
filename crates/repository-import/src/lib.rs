//! Imports the mods of public repositories and ZIP files that have a `mod.yml`.
//!
//! Only the documented format of that file is used. Nothing of a mod is run.

mod address;
mod archive;
mod error;
mod files;
mod games;
mod git;
mod identity;
mod limits;
mod manifest;
mod package;
mod prepared;
mod presentation;
mod review;
mod script_review;
#[cfg(test)]
mod tests;

pub use archive::inspect_legacy_archive_with_progress;
pub use error::ImportError;
pub use games::known_game;
pub use git::{import_repository, inspect_repository, inspect_repository_with_progress};
pub use identity::package_id_prefix;
pub use prepared::{DetachedRepository, ImportProgress, PreparedRepository, RepositoryImport};
pub use review::{RepositoryDependencyReview, RepositoryReview};
pub use script_review::ScriptReview;
