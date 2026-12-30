//! Paths inside a game that cannot leave its folder.

use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::path::{Component, PathBuf};
use thiserror::Error;

const MAX_VIRTUAL_PATH_LENGTH: usize = 4096;

/// A normalized, game-relative path independent of the host filesystem.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct VirtualPath(pub(super) String);

/// Error returned when a virtual game path is unsafe or ambiguous.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VirtualPathError {
    /// No path was provided.
    #[error("a virtual path cannot be empty")]
    Empty,
    /// The path exceeds the supported size.
    #[error("a virtual path cannot exceed {MAX_VIRTUAL_PATH_LENGTH} bytes")]
    TooLong,
    /// The path is absolute or contains a host-specific prefix.
    #[error("virtual path '{0}' must be relative")]
    Absolute(String),
    /// The path contains an empty, current, or parent segment.
    #[error("virtual path '{0}' contains an unsafe segment")]
    UnsafeSegment(String),
    /// The path contains a NUL byte or a host drive separator.
    #[error("virtual path '{0}' contains a forbidden character")]
    ForbiddenCharacter(String),
}

impl VirtualPath {
    /// Normalizes separators and validates a virtual path.
    pub fn new(value: impl Into<String>) -> Result<Self, VirtualPathError> {
        let original = value.into();
        if original.is_empty() {
            return Err(VirtualPathError::Empty);
        }
        if original.len() > MAX_VIRTUAL_PATH_LENGTH {
            return Err(VirtualPathError::TooLong);
        }

        let normalized = original.replace('\\', "/");
        if normalized.starts_with('/') {
            return Err(VirtualPathError::Absolute(original));
        }
        if normalized.contains('\0') || normalized.contains(':') {
            return Err(VirtualPathError::ForbiddenCharacter(original));
        }
        if normalized
            .split('/')
            .any(|segment| segment.is_empty() || matches!(segment, "." | ".."))
        {
            return Err(VirtualPathError::UnsafeSegment(original));
        }

        Ok(Self(normalized))
    }

    /// Returns the normalized path using `/` separators.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for VirtualPath {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl TryFrom<String> for VirtualPath {
    type Error = VirtualPathError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// A safe path relative to an installation or transaction directory.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "PathBuf", into = "PathBuf")]
pub struct InstallPath(pub(super) PathBuf);

/// Error returned when an installation-relative path could escape its root.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InstallPathError {
    /// No path components were provided.
    #[error("an installation path cannot be empty")]
    Empty,
    /// The path is absolute or contains a prefix, parent, or current component.
    #[error("installation path '{0}' is not safely relative")]
    Unsafe(PathBuf),
}

impl InstallPath {
    /// Creates a validated relative host path.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, InstallPathError> {
        let path = path.into();
        if path.as_os_str().is_empty() {
            return Err(InstallPathError::Empty);
        }
        if path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(InstallPathError::Unsafe(path));
        }
        Ok(Self(path))
    }

    /// Returns the relative path.
    #[must_use]
    pub fn as_path(&self) -> &std::path::Path {
        &self.0
    }
}

impl TryFrom<PathBuf> for InstallPath {
    type Error = InstallPathError;

    fn try_from(value: PathBuf) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<VirtualPath> for String {
    fn from(value: VirtualPath) -> Self {
        value.0
    }
}

impl From<InstallPath> for PathBuf {
    fn from(value: InstallPath) -> Self {
        value.0
    }
}

/// Whether every system accepts the name of a file or folder. Windows is the most strict.
#[must_use]
pub fn is_portable_name(name: &str) -> bool {
    let is_forbidden =
        |letter: char| letter < ' ' || matches!(letter, '<' | '>' | ':' | '"' | '|' | '?' | '*');
    if name.is_empty()
        || name.ends_with(['.', ' '])
        || name.contains(['/', '\\'])
        || name.chars().any(is_forbidden)
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let is_port = |name: &str| {
        let number = stem.strip_prefix(name);
        number.is_some_and(|number| matches!(number.as_bytes(), [b'1'..=b'9']))
    };
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") && !is_port("COM") && !is_port("LPT")
}
