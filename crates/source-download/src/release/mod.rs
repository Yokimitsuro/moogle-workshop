//! The files that a repository publishes on GitHub, in its releases.

mod ahead;
mod error;
mod github;
mod list;
mod remote;
mod save;
#[cfg(test)]
mod tests;

pub use error::ReleaseError;
pub use github::{GitHub, is_github, repository_name};
pub use list::{MAX_DOWNLOAD_BYTES, Release, ReleaseFile};
pub use remote::RemoteFile;
pub use save::save_file;

use std::io::Read;
use std::ops::Range;

/// Where the releases come from. Several connections can use it at once.
pub trait Releases: Sync {
    /// The last version of a repository, which is `owner/name`.
    fn last(&self, repository: &str) -> Result<Release, ReleaseError>;

    /// A part of a file. The answer can go on after its end.
    fn open(&self, file: &ReleaseFile, part: Range<u64>) -> Result<Box<dyn Read>, ReleaseError>;
}
