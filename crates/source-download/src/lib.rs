//! Downloads mods from a URL to a separate folder. It never touches a game, and it does not
//! trust the name of a file. It also asks repositories for their last version
//! and downloads parts of it.

mod address;
mod client;
mod download;
mod error;
mod fetch;
mod kind;
mod quarantine;
mod repository;
mod review;
#[cfg(test)]
mod tests;

pub use address::is_public_ip;
pub use download::download_with_progress;
pub use error::DownloadError;
pub use fetch::LastVersion;
pub use kind::SourceKind;
pub use quarantine::QuarantinedSource;
pub use repository::{latest_commits, new_address};
pub use review::{ReviewedSource, review_source_url};
