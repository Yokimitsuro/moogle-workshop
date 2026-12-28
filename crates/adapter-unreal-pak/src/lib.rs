//! Installs mods for the Unreal games. Each mod is a PAK file that the game loads.

mod adapter;
mod error;
mod games;
mod io;
mod plan;
mod prepared;
#[cfg(test)]
mod tests;

pub use adapter::UnrealPakAdapter;
pub use error::Error;
pub use games::{BBS_02_GAME, KH3_GAME, edition_for_game, is_managed_install_path};
pub use moogle_adapter_api::{BuildEvent, Observer};
pub use plan::TARGET_PREFIX;
pub use prepared::PreparedUnrealPakBuild;
