//! The Nintendo DS games, which are played in KHMelonMix with the ROM of the player.

use crate::ports::DAYS_PORT;

pub const DAYS_DS: &str = "kh-358-2-days";
pub const RECODED_DS: &str = "kh-recoded";
/// Both games are one product for the application.
pub const DS_PRODUCT: &str = "khmelonmix";
pub const DS_EDITION: &str = "khmelonmix-ds";

/// The two places where 358/2 Days can be played. Some mods work in both.
pub const DAYS_GAMES: [&str; 2] = [DAYS_DS, DAYS_PORT];

#[must_use]
pub fn is_ds_game(game: &str) -> bool {
    [DAYS_DS, RECODED_DS].contains(&game)
}
