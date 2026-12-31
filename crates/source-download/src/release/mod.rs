//! The files that a repository publishes on GitHub, in its releases.

mod error;
mod github;
mod list;
mod remote;

pub use error::ReleaseError;
pub use github::{GitHub, is_github, repository_name};
pub use list::{MAX_DOWNLOAD_BYTES, Release, ReleaseFile};
pub use remote::{RemoteFile, save_file};

use std::io::Read;

/// Where the releases come from.
pub trait Releases {
    /// The last version of a repository, which is `owner/name`.
    fn last(&self, repository: &str) -> Result<Release, ReleaseError>;

    /// The contents of a file, from the byte `start`.
    fn open(&self, file: &ReleaseFile, start: u64) -> Result<Box<dyn Read>, ReleaseError>;
}
