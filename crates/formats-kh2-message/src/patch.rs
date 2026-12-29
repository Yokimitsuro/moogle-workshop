//! The YAML of a patch: the text of each message in each language.

use crate::error::MessagePatchError;
use crate::{MAX_PATCH_BYTES, MessageLanguage};
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::fmt;

const MAX_PATCH_MESSAGES: usize = 65_536;

/// A number, or a text such as `0x1f`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MessageId(pub(crate) u32);

impl<'de> Deserialize<'de> for MessageId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct IdVisitor;
        impl Visitor<'_> for IdVisitor {
            type Value = MessageId;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a non-negative integer or a 0x-prefixed message id")
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u32::try_from(value)
                    .map(MessageId)
                    .map_err(|_| E::custom("message id exceeds u32"))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u32::try_from(value)
                    .map(MessageId)
                    .map_err(|_| E::custom("message id must be a non-negative u32"))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                let parsed = value
                    .strip_prefix("0x")
                    .or_else(|| value.strip_prefix("0X"))
                    .map_or_else(|| value.parse::<u32>(), |hex| u32::from_str_radix(hex, 16));
                parsed
                    .map(MessageId)
                    .map_err(|_| E::custom("invalid message id"))
            }
        }
        deserializer.deserialize_any(IdVisitor)
    }
}

#[derive(Debug)]
pub(crate) struct MessageEdit {
    pub(crate) id: MessageId,
    /// The text of each column. The last one counts when a column is repeated.
    texts: BTreeMap<String, Option<String>>,
}

impl<'de> Deserialize<'de> for MessageEdit {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct EditVisitor;
        impl<'de> Visitor<'de> for EditVisitor {
            type Value = MessageEdit;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a message with its id and its texts")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut id = None;
                let mut texts = BTreeMap::new();
                while let Some(column) = map.next_key::<String>()? {
                    if column == "id" {
                        id = Some(map.next_value()?);
                    } else {
                        texts.insert(column, map.next_value()?);
                    }
                }
                let id = id.ok_or_else(|| de::Error::missing_field("id"))?;
                Ok(MessageEdit { id, texts })
            }
        }
        deserializer.deserialize_map(EditVisitor)
    }
}

impl MessageEdit {
    pub(crate) fn text(&self, language: MessageLanguage) -> Option<&str> {
        let column = match language {
            MessageLanguage::English => "en",
            MessageLanguage::French => "fr",
            MessageLanguage::German => "gr",
            MessageLanguage::Italian => "it",
            MessageLanguage::Spanish => "sp",
            MessageLanguage::Japanese => "jp",
        };
        self.texts.get(column)?.as_deref()
    }
}

pub(crate) fn read(yaml: &[u8]) -> Result<Vec<MessageEdit>, MessagePatchError> {
    if yaml.len() > MAX_PATCH_BYTES {
        return Err(MessagePatchError::PatchTooLarge);
    }
    let yaml = yaml.strip_prefix(b"\xef\xbb\xbf").unwrap_or(yaml);
    let edits: Vec<MessageEdit> = serde_yaml_ng::from_slice(yaml)
        .map_err(|error| MessagePatchError::InvalidPatch(error.to_string()))?;
    if edits.is_empty() || edits.len() > MAX_PATCH_MESSAGES {
        return Err(MessagePatchError::InvalidPatch(
            "message patch must contain a bounded non-empty sequence".into(),
        ));
    }
    Ok(edits)
}
