use std::path::PathBuf;
use thiserror::Error;

/// Failure before any bounded marker candidates can be inspected.
#[derive(Debug, Error)]
pub enum ValidationError {
    /// Product ID is outside the canonical product catalog.
    #[error("unknown product '{0}'")]
    UnknownProduct(String),
    /// A catalog product has no corresponding executable probe.
    #[error("product '{0}' has no PC installation probe")]
    MissingProbe(String),
    /// Root is empty, relative, or unreasonably long.
    #[error("installation root must be a bounded absolute path")]
    UnsafeRoot,
    /// Root does not name an existing directory.
    #[error("installation root does not exist or is not a directory: {0}")]
    MissingRoot(PathBuf),
    /// The existing root cannot be canonicalized.
    #[error("cannot canonicalize installation root '{}': {source}", path.display())]
    CanonicalizeRoot {
        /// Supplied root.
        path: PathBuf,
        /// Filesystem failure.
        #[source]
        source: std::io::Error,
    },
    /// A built-in candidate violated the safe relative-path contract.
    #[error("invalid built-in executable marker '{0}'")]
    InvalidProbePath(&'static str),
}
