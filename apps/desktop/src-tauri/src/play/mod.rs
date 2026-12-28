//! Prepares a profile, installs it in the game folder and starts the game.

mod adapter;
mod apply;
pub(crate) mod approved_code;
mod clients;
pub(crate) mod commands;
#[cfg(windows)]
pub(crate) mod game_exit;
mod jobs;
pub(crate) mod launch;
#[cfg(test)]
mod pipeline_tests;
mod process;
mod restore;
#[cfg(test)]
mod speed_tests;
mod status;
#[cfg(test)]
mod tests;
mod unreal;

pub(crate) use clients::require_stopped_clients;
pub use jobs::Jobs;

type Result<T> = std::result::Result<T, String>;
