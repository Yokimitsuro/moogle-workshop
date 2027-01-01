//! The large files of a mod. They do not fit in its repository, so its author publishes them in a
//! release of GitHub.

mod choose;
mod contents;
mod directory;
mod fetch;
mod fetched;
mod remote_zip;

pub use choose::{ReleaseDownload, version_mark};
pub(crate) use choose::{choose, needs_recipe};
#[cfg(test)]
pub(crate) use directory::Directory;
pub(crate) use fetch::{Fetcher, PAUSE};
pub(crate) use fetched::{Fetched, clear};
pub use remote_zip::is_for_game;
