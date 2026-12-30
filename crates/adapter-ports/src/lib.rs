//! Installs mods in the PC ports of 358/2 Days and coded. Their mods are loose files.
//!
//! 358/2 Days has a folder for each mod, so its own files never change. In coded the mods
//! replace files of the game, so the original ones are kept.

mod coded;
mod days;
mod error;
mod files;
mod game;
mod names;
#[cfg(test)]
mod tests;

pub use coded::{CodedAdapter, PreparedFiles, shared_file};
pub use days::{Choices, DaysMods, Listed, ModFolder, OwnMod, PreparedMods, read_plan};
pub use error::Error;
pub use game::{edition_for_game, fingerprint, game_at, is_managed_install_path, program_of};
pub use moogle_adapter_api::{BuildEvent, Observer};
