//! Reads and rebuilds the packages of the PC versions. See `docs/formats/pc-hed-pkg.md`.

mod bundle;
mod copy;
mod decoding;
mod error;
mod index;
mod rebuild;
mod size;
#[cfg(test)]
mod tests;

pub use bundle::{Bundle, Section};
pub use copy::{Control, copy_range};
pub use error::PackageError;
pub use index::{Index, IndexEntry, path_hash};
pub use rebuild::{BaseReplacement, Replacement, rebuild, rebuild_with_base};

pub const MAX_PACKAGE: u64 = 64 * 1024 * 1024 * 1024;
/// The game reads the sizes as signed numbers. KH1 has a file of 1 GB, `end.dat`.
pub const MAX_PAYLOAD: u64 = i32::MAX as u64;
