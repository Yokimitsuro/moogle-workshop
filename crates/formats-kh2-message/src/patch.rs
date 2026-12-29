//! The YAML of a patch: the text of each message in each language.

use crate::error::MessagePatchError;
use crate::{MAX_PATCH_BYTES, MessageLanguage};
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MessageEdit {
    pub(crate) id: MessageId,
    #[serde(default)]
    en: Option<String>,
    #[serde(default)]
    fr: Option<String>,
    #[serde(default)]
    gr: Option<String>,
    #[serde(default)]
    it: Option<String>,
    #[serde(default)]
    sp: Option<String>,
    #[serde(default)]
    jp: Option<String>,
    /// The Japanese scenes, which have other letters. They are not changed yet.
    #[serde(default, rename = "je")]
    _scenes: Option<String>,
}

impl MessageEdit {
    pub(crate) fn text(&self, language: MessageLanguage) -> Option<&str> {
        match language {
            MessageLanguage::English => self.en.as_deref(),
            MessageLanguage::French => self.fr.as_deref(),
            MessageLanguage::German => self.gr.as_deref(),
            MessageLanguage::Italian => self.it.as_deref(),
            MessageLanguage::Spanish => self.sp.as_deref(),
            MessageLanguage::Japanese => self.jp.as_deref(),
        }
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
