//! Prepares a profile, installs it in the game folder and starts the game.

mod apply;
pub(crate) mod approved_code;
mod clients;
pub(crate) mod commands;
pub(crate) mod game_exit;
mod jobs;
pub(crate) mod launch;
#[cfg(test)]
mod pipeline_tests;
mod restore;
pub(crate) mod saves;
#[cfg(test)]
mod speed_tests;
mod start;
mod status;
#[cfg(test)]
mod tests;

pub(crate) use clients::{require_closed_emulator, require_closed_melon_mix};
pub use jobs::Jobs;
pub(crate) use start::documents_of;

type Result<T> = std::result::Result<T, String>;

/// Whether the mods of this application can go in a game.
pub(crate) fn can_install_mods(game: &str) -> bool {
    moogle_adapter_pc::edition_for_game(game).is_some()
        || moogle_adapter_unreal_pak::edition_for_game(game).is_some()
        || moogle_adapter_ports::edition_for_game(game).is_some()
}

/// Errors arrive at the interface as text.
trait Explain<T> {
    fn explain(self) -> Result<T>;
}

impl<T, E: std::fmt::Display> Explain<T> for std::result::Result<T, E> {
    fn explain(self) -> Result<T> {
        self.map_err(|error| error.to_string())
    }
}
