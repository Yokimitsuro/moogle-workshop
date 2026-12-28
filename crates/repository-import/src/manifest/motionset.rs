//! The type of a motion set, which authors write as a name or as a number.

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LegacyMotionsetType {
    Default,
    Player,
    Raw,
}

impl<'de> Deserialize<'de> for LegacyMotionsetType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct MotionsetVisitor;

        impl Visitor<'_> for MotionsetVisitor {
            type Value = LegacyMotionsetType;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("Default, Player, Raw, or their numeric value 0, 1, or 2")
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                match value.to_ascii_lowercase().as_str() {
                    "default" => Ok(LegacyMotionsetType::Default),
                    "player" => Ok(LegacyMotionsetType::Player),
                    "raw" => Ok(LegacyMotionsetType::Raw),
                    _ => Err(E::invalid_value(de::Unexpected::Str(value), &self)),
                }
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                match value {
                    0 => Ok(LegacyMotionsetType::Default),
                    1 => Ok(LegacyMotionsetType::Player),
                    2 => Ok(LegacyMotionsetType::Raw),
                    _ => Err(E::invalid_value(de::Unexpected::Unsigned(value), &self)),
                }
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u64::try_from(value)
                    .map_err(|_| E::invalid_value(de::Unexpected::Signed(value), &self))
                    .and_then(|value| self.visit_u64(value))
            }
        }

        deserializer.deserialize_any(MotionsetVisitor)
    }
}
