//! The largest scripts that are accepted.

pub const MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TOTAL_SOURCE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_BINARY_BYTES: usize = 8 * 1024 * 1024;

pub(crate) const MAX_INCLUDE_DEPTH: usize = 32;
pub(crate) const MAX_INCLUDE_FILES: usize = 256;
pub(crate) const MAX_STATEMENTS: usize = 1_000_000;
