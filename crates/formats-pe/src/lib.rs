//! Reads the header of Windows programs, and never runs them.

mod error;
mod header;
mod inspect;
#[cfg(test)]
mod tests;

pub use error::PeError;
pub use header::{Machine, PeHeader, PeKind};
pub use inspect::{DEFAULT_MAX_PE_OFFSET, inspect_pe};
