//! Installs mods in the PC ports of 358/2 Days and coded, and in Melody of Memory. Their mods are
//! loose files, like the videos of the collections.
//!
//! 358/2 Days has a folder for each mod, so its own files never change. In the others the mods
//! replace files of the game, so the original ones are kept.

mod days;
mod error;
mod files;
mod game;
mod loose;
mod melody;
#[cfg(test)]
mod tests;

pub use days::{Choices, DaysMods, Listed, ModFolder, OwnMod, PreparedMods, read_plan};
pub use error::Error;
pub use game::{edition_for_game, fingerprint, game_at, is_managed_install_path, program_of};
pub use loose::{LooseFiles, LooseFilesAdapter, PreparedFiles, shared_file};
pub use melody::{MelodyFiles, has_installed_mods};
pub use moogle_adapter_api::{BuildEvent, Observer};
pub use moogle_extraction::Extracted;
pub use moogle_formats_mom_bundle::Password;
