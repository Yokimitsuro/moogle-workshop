//! Downloads of files that are published in the releases of GitHub.

mod client;
pub(crate) mod lua_backend;
pub(crate) mod panacea;
/// Files that are always the same, checked against a fixed size and SHA-256.
pub(super) mod pinned;
pub(crate) mod release_file;
