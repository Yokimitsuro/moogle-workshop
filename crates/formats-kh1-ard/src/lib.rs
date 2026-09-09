//! Bounded, in-place-compatible patches for the KH1 ARD resource-name table.
//! This crate only transforms caller-owned bytes and never accesses an installation.
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::fmt;
use thiserror::Error;

pub const MAX_ARD_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_PATCH_BYTES: usize = 256 * 1024;
const ENTRY_COUNT: usize = 32;
const OFFSET_COUNT: usize = ENTRY_COUNT + 1;
const HEADER_BYTES: usize = 4 + OFFSET_COUNT * 4;
const RESOURCE_ENTRY: usize = 5;
const NAME_BYTES: usize = 0x20;
const MAX_REPLACEMENTS: usize = 16_384;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ArdResourceError {
    #[error("invalid or unsupported KH1 ARD: {0}")]
    Invalid(&'static str),
    #[error("invalid KH1 ARD resource patch: {0}")]
    Patch(String),
    #[error("KH1 ARD resource limit exceeded")]
    Limit,
    #[error("KH1 ARD resource patch cancelled")]
    Cancelled,
}

#[derive(Debug)]
struct Replacements(BTreeMap<usize, String>);

impl<'de> Deserialize<'de> for Replacements {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ReplacementsVisitor;

        impl<'de> Visitor<'de> for ReplacementsVisitor {
            type Value = Replacements;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from zero-based resource indexes to ASCII names")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut values = BTreeMap::new();
                while let Some((index, name)) = map.next_entry::<usize, String>()? {
                    if values.insert(index, name).is_some() {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate resource index {index}"
                        )));
                    }
                    if values.len() > MAX_REPLACEMENTS {
                        return Err(serde::de::Error::custom("too many resource replacements"));
                    }
                }
                Ok(Replacements(values))
            }
        }

        deserializer.deserialize_map(ReplacementsVisitor)
    }
}

fn u32_at(bytes: &[u8], offset: usize) -> usize {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("fixed field")) as usize
}

fn resource_range(bytes: &[u8]) -> Result<std::ops::Range<usize>, ArdResourceError> {
    if bytes.len() > MAX_ARD_BYTES {
        return Err(ArdResourceError::Limit);
    }
    if bytes.len() < HEADER_BYTES || u32_at(bytes, 0) != ENTRY_COUNT {
        return Err(ArdResourceError::Invalid("header"));
    }
    let offsets: Vec<_> = (0..OFFSET_COUNT)
        .map(|index| u32_at(bytes, 4 + index * 4))
        .collect();
    if offsets[0] < HEADER_BYTES {
        return Err(ArdResourceError::Invalid("first offset"));
    }
    for pair in offsets.windows(2).take(ENTRY_COUNT) {
        if pair[0] > pair[1] {
            return Err(ArdResourceError::Invalid("descending offsets"));
        }
    }
    if offsets.iter().any(|offset| *offset > bytes.len()) {
        return Err(ArdResourceError::Invalid("offset outside file"));
    }
    let start = offsets[RESOURCE_ENTRY];
    let end = offsets[RESOURCE_ENTRY + 1];
    let length = end
        .checked_sub(start)
        .ok_or(ArdResourceError::Invalid("resource range"))?;
    if end > bytes.len() || length == 0 || length % NAME_BYTES != 0 {
        return Err(ArdResourceError::Invalid("resource table"));
    }
    Ok(start..end)
}

/// Applies one declarative resource-name patch while preserving every byte
/// outside the fixed-size resource table. Existing slots may be renamed but
/// cannot be inserted or removed.
pub fn patch_resource_names(
    input: &[u8],
    yaml: &[u8],
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<u8>, ArdResourceError> {
    if cancelled() {
        return Err(ArdResourceError::Cancelled);
    }
    if yaml.len() > MAX_PATCH_BYTES {
        return Err(ArdResourceError::Limit);
    }
    let range = resource_range(input)?;
    let replacements: Replacements = serde_yaml_ng::from_slice(yaml)
        .map_err(|error| ArdResourceError::Patch(error.to_string()))?;
    if replacements.0.is_empty() {
        return Err(ArdResourceError::Patch(
            "at least one replacement is required".into(),
        ));
    }
    let slots = range.len() / NAME_BYTES;
    let mut output = input.to_vec();
    for (index, name) in replacements.0 {
        if cancelled() {
            return Err(ArdResourceError::Cancelled);
        }
        if index >= slots {
            return Err(ArdResourceError::Patch(format!(
                "resource index {index} is outside the existing 0..{} range",
                slots - 1
            )));
        }
        if name.is_empty() {
            return Err(ArdResourceError::Patch(format!(
                "resource index {index} has an empty name"
            )));
        }
        if name.len() >= NAME_BYTES || !name.is_ascii() || name.as_bytes().contains(&0) {
            return Err(ArdResourceError::Patch(format!(
                "resource index {index} requires 1 to 31 non-NUL ASCII bytes"
            )));
        }
        let start = range.start + index * NAME_BYTES;
        output[start..start + NAME_BYTES].fill(0);
        output[start..start + name.len()].copy_from_slice(name.as_bytes());
    }
    if cancelled() {
        return Err(ArdResourceError::Cancelled);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0xCC; 512];
        bytes[..4].copy_from_slice(&(ENTRY_COUNT as u32).to_le_bytes());
        let offsets: Vec<u32> = (0..OFFSET_COUNT)
            .map(|index| {
                if index <= 5 {
                    160
                } else {
                    224 + ((index - 6) * 8) as u32
                }
            })
            .collect();
        for (index, offset) in offsets.iter().enumerate() {
            bytes[4 + index * 4..8 + index * 4].copy_from_slice(&offset.to_le_bytes());
        }
        bytes[160..192].fill(0);
        bytes[160..168].copy_from_slice(b"old.mdls");
        bytes[192..224].fill(0);
        bytes[192..200].copy_from_slice(b"old.mset");
        bytes
    }

    #[test]
    fn replaces_only_selected_fixed_slots() {
        let original = fixture();
        let patched =
            patch_resource_names(&original, b"0: hero.mdls\n1: hero.mset\n", &|| false).unwrap();
        assert_eq!(&patched[160..169], b"hero.mdls");
        assert_eq!(&patched[192..201], b"hero.mset");
        assert!(patched[169..192].iter().all(|byte| *byte == 0));
        assert_eq!(&patched[..160], &original[..160]);
        assert_eq!(&patched[224..], &original[224..]);
        assert_eq!(patched.len(), original.len());
    }

    #[test]
    fn rejects_invalid_archive_and_patch_inputs() {
        assert!(matches!(
            patch_resource_names(b"short", b"0: name\n", &|| false),
            Err(ArdResourceError::Invalid(_))
        ));
        let original = fixture();
        for yaml in [
            b"2: outside\n".as_slice(),
            b"0: ''\n",
            b"0: caf\xC3\xA9\n",
            b"0: this_name_is_longer_than_thirty_one_ascii_bytes.bin\n",
            b"{}\n",
            b"0: one\n0: two\n",
        ] {
            assert!(patch_resource_names(&original, yaml, &|| false).is_err());
        }
    }

    #[test]
    fn honours_cancellation_without_returning_partial_output() {
        assert_eq!(
            patch_resource_names(&fixture(), b"0: hero.mdls\n", &|| true),
            Err(ArdResourceError::Cancelled)
        );
    }
}
