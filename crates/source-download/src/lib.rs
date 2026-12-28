//! Downloads mods from a URL to a separate folder. It never touches a game, and it does not
//! trust the name of a file.

mod address;
mod download;
mod error;
mod kind;
mod quarantine;
mod review;
#[cfg(test)]
mod tests;

pub use download::download_with_progress;
pub use error::DownloadError;
pub use kind::SourceKind;
pub use quarantine::QuarantinedSource;
pub use review::{ReviewedSource, review_source_url};
