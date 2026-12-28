//! The largest files that are accepted.

/// Maximum accepted base table size.
pub const MAX_TABLE_BYTES: usize = 8 * 1024 * 1024;
/// Maximum accepted declarative patch size.
pub const MAX_PATCH_BYTES: usize = 1024 * 1024;
pub(crate) const MAX_PATCH_ENTRIES: usize = 4096;
