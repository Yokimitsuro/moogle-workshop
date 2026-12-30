//! Changes the names of the resources of a KH1 map (`.ard`).
//!
//! It only works with bytes in memory. Nothing here opens files of the game.

mod error;
mod patch;
mod replacements;
mod table;
#[cfg(test)]
mod tests;

pub use error::ArdResourceError;
pub use patch::{MAX_ARD_BYTES, MAX_PATCH_BYTES, patch_resource_names};
