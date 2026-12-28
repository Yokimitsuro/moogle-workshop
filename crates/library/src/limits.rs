//! The largest library that is accepted.

/// Current on-disk library schema.
pub const LIBRARY_SCHEMA_VERSION: u32 = 1;
pub(crate) const MAX_PACKAGES: usize = 4_096;
pub(crate) const MAX_PROFILES: usize = 256;
pub(crate) const MAX_MODS_PER_PROFILE: usize = 4_096;
pub(crate) const MAX_VARIANTS_PER_PACKAGE: usize = 1_024;
pub(crate) const MAX_RELATIONS_PER_PACKAGE: usize = 1_024;
pub(crate) const MAX_AUTHORS: usize = 64;
pub(crate) const MAX_DISPLAY_TEXT_BYTES: usize = 256;
pub(crate) const MAX_PATH_BYTES: usize = 4_096;
