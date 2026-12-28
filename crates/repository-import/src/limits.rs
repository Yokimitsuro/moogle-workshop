//! The largest sizes that are accepted. They stop broken or hostile files.

pub(crate) const MAX_RECEIVED_BYTES: usize = 2 * 1024 * 1024 * 1024;
pub(crate) const MAX_OBJECTS: usize = 100_000;
pub(crate) const MAX_ASSETS: usize = 50_000;
pub(crate) const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024;
pub(crate) const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
pub(crate) const MAX_TOTAL_BYTES: u64 = 16 * 1024 * 1024 * 1024;
pub(crate) const MAX_ARCHIVE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
pub(crate) const MAX_ARCHIVE_ENTRIES: usize = 100_000;
pub(crate) const MAX_COMPRESSION_RATIO: u64 = 200;
/// Game files can be almost empty, so only large entries are suspicious.
pub(crate) const COMPRESSION_RATIO_GRACE: u64 = 64 * 1024 * 1024;
