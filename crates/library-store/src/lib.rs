//! Saves the mods and the profiles in one file, and reads them again.

mod error;
mod store;
#[cfg(test)]
mod tests;

pub use error::StoreError;
pub use store::{LibraryStore, MAX_LIBRARY_BYTES};
