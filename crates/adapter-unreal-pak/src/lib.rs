//! Installs mods for the Unreal games: PAK files that the game also loads, and videos that take
//! the place of the ones of the game.

mod adapter;
mod error;
mod extraction;
mod games;
mod io;
mod plan;
mod prepared;
#[cfg(test)]
mod tests;

pub use adapter::UnrealPakAdapter;
pub use error::Error;
pub use extraction::GamePaks;
pub use games::{
    BBS_02_GAME, KH3_GAME, edition_for_game, is_managed_install_path, movie_path, project_of,
    shared_file,
};
pub use moogle_adapter_api::{BuildEvent, Observer};
pub use moogle_extraction::Extracted;
pub use moogle_formats_unreal_pak::{Error as PakError, Key};
pub use plan::TARGET_PREFIX;
pub use prepared::PreparedUnrealPakBuild;
