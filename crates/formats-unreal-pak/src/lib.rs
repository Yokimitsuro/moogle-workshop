//! The PAK files of Unreal Engine 4, as the ones of Kingdom Hearts III and 0.2.
//!
//! The encrypted ones need the key of the game, which the person must have. It is not here.

mod entry;
mod error;
mod key;
mod reader;
#[cfg(test)]
mod tests;
mod writer;

pub use entry::Entry;
pub use error::Error;
pub use key::Key;
pub use reader::Pak;
pub use writer::PakWriter;

const MAGIC: u32 = 0x5A6F_12E1;
/// The version of the PAK files of both games.
const VERSION: u32 = 4;
/// Where the paths begin, seen from the program of the game.
const MOUNT: &str = "../../../";
