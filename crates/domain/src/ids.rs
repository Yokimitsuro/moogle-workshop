//! Names that identify mods, games, versions and stores.

use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;
use thiserror::Error;
use uuid::Uuid;

const MAX_ID_LENGTH: usize = 128;

/// Error returned when a stable identifier is malformed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IdError {
    /// The identifier was empty.
    #[error("an identifier cannot be empty")]
    Empty,
    /// The identifier exceeds the supported length.
    #[error("an identifier cannot exceed {MAX_ID_LENGTH} bytes")]
    TooLong,
    /// The identifier contains a character outside the portable identifier set.
    #[error("identifier '{0}' contains unsupported characters")]
    InvalidCharacters(String),
}

fn validate_id(value: &str) -> Result<(), IdError> {
    if value.is_empty() {
        return Err(IdError::Empty);
    }
    if value.len() > MAX_ID_LENGTH {
        return Err(IdError::TooLong);
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(IdError::InvalidCharacters(value.to_owned()));
    }
    Ok(())
}

macro_rules! string_id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Creates a validated identifier.
            pub fn new(value: impl Into<String>) -> Result<Self, IdError> {
                let value = value.into();
                validate_id(&value)?;
                Ok(Self(value))
            }

            /// Returns the identifier as text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Display for $name {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl FromStr for $name {
            type Err = IdError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::new(value)
            }
        }

        impl TryFrom<String> for $name {
            type Error = IdError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

string_id!(
    GameId,
    "Stable identifier for a game supported by an adapter."
);

string_id!(
    EditionId,
    "Stable identifier for a game edition or release family."
);

string_id!(
    StoreId,
    "Stable identifier for a store, emulator, or distribution source."
);

string_id!(
    AdapterId,
    "Stable identifier for a game adapter implementation."
);

string_id!(ModId, "Stable identifier for a mod package.");

string_id!(
    AssetNamespace,
    "Adapter-owned namespace for an opaque asset key."
);

string_id!(AssetKey, "Adapter-owned opaque asset key.");

string_id!(
    AssetPartition,
    "Adapter-owned storage partition containing a named asset."
);

macro_rules! uuid_id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Creates a new random identifier.
            #[must_use]
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            /// Returns the underlying UUID.
            #[must_use]
            pub fn as_uuid(self) -> Uuid {
                self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl Display for $name {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
                Display::fmt(&self.0, formatter)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(value).map(Self)
            }
        }
    };
}

uuid_id!(
    InstallationId,
    "Unique identifier for a detected installation."
);

uuid_id!(ProfileId, "Unique identifier for a local mod profile.");

uuid_id!(PlanId, "Unique identifier for an immutable patch plan.");

uuid_id!(
    TransactionId,
    "Unique identifier for an installation transaction."
);
