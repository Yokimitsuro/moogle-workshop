//! Reads and rebuilds BAR files, which hold other files of KH2. See `docs/formats/kh2-bar.md`.

mod directory;
mod error;
mod rebuild;
mod stream;
#[cfg(test)]
mod tests;

pub use directory::{
    Directory, Entry, MotionsetType, Selector, read_directory, read_entry_bounded,
};
pub use error::BarError;
pub use rebuild::{Replacement, create_to_new_file, rebuild_to_new_file};
