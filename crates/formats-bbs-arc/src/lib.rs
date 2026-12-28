//! Reads and rebuilds ARC files, which hold other files of Birth by Sleep.

mod directory;
mod error;
mod name;
mod rebuild;
mod stream;
#[cfg(test)]
mod tests;

pub use directory::{Directory, Entry, read_directory, read_entry_bounded};
pub use error::ArcError;
pub use name::valid_name;
pub use rebuild::{Replacement, rebuild_to_new_file};
