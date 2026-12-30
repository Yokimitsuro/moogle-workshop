//! Changes the data tables of KH2.
//!
//! Each patch is a YAML file with the values that change. Nothing here opens files of the game.

mod bytes;
mod error;
mod limits;
mod names;
mod patch;
mod records;
mod tables;
#[cfg(test)]
mod tests;
mod worlds;

pub use error::ListPatchError;
pub use limits::{MAX_PATCH_BYTES, MAX_TABLE_BYTES};
pub use tables::*;
