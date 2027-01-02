//! Optional KHMelonMix: downloads a known version and can always be undone.

mod assets;
pub(crate) mod commands;
mod config;
mod install;
mod jobs;
mod legacy;
mod mods;
#[cfg(test)]
mod mods_tests;
mod paths;
mod program;
mod release;
mod saves;
mod setup;
mod status;
#[cfg(test)]
mod tests;

pub use jobs::Jobs;
pub(crate) use legacy::migrate_legacy_collection_transactions;
pub(crate) use mods::forget_profile;
pub(crate) use saves::{SavedGame, copy_saved_games, saved_games};
pub(crate) use status::has_days;

use serde::{Deserialize, Serialize};

type Result<T> = std::result::Result<T, String>;

const PRODUCT: &str = "kh-1.5-2.5";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallMode {
    Standalone,
    Collection,
}
