//! Plays a Nintendo DS game with mods.
//!
//! The mods go into a copy of the ROM. The one of the player is only read.

mod changes;
mod copy;
mod error;
mod game;
mod rom;
#[cfg(test)]
mod tests;

pub use error::Error;
pub use game::{ModdedGame, is_saved_game, saved_game_of};
pub use rom::Rom;
