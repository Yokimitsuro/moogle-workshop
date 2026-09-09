use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u32,
};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const POINTER_COUNT: usize = 70;
const SET_COUNT: usize = 24;
const WORD_BYTES: usize = 4;
const POINTER_TABLE_BYTES: usize = POINTER_COUNT * WORD_BYTES;

const SET_NAMES: [(&str, usize); 25] = [
    ("Sora", 0),
    ("SoraNM", 1),
    ("Donald", 2),
    ("DonaldNM", 3),
    ("Goofy", 4),
    ("GoofyLK", 5),
    ("GoofyNM", 6),
    ("Aladdin", 7),
    ("Auron", 8),
    ("Mulan", 9),
    ("Ping", 9),
    ("Tron", 10),
    ("Mickey", 11),
    ("Beast", 12),
    ("Jack", 13),
    ("Simba", 14),
    ("Sparrow", 15),
    ("Riku", 16),
    ("SparrowHuman", 17),
    ("SoraTR", 18),
    ("SoraWI", 19),
    ("DonaldTR", 20),
    ("DonaldWI", 21),
    ("GoofyTR", 22),
    ("GoofyWI", 23),
];

#[derive(Debug)]
struct SetEdits(BTreeMap<usize, u32>);

impl<'de> Deserialize<'de> for SetEdits {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct SetVisitor;

        impl<'de> Visitor<'de> for SetVisitor {
            type Value = SetEdits;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from WENT indexes to object ids")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut edits = BTreeMap::new();
                while let Some((index, object_id)) = map.next_entry::<u32, u32>()? {
                    if edits.len() >= MAX_PATCH_ENTRIES {
                        return Err(serde::de::Error::custom("too many WENT edits"));
                    }
                    let index = usize::try_from(index)
                        .map_err(|_| serde::de::Error::custom("WENT index is too large"))?;
                    if edits.insert(index, object_id).is_some() {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate WENT index {index}"
                        )));
                    }
                }
                Ok(SetEdits(edits))
            }
        }

        deserializer.deserialize_map(SetVisitor)
    }
}

#[derive(Debug)]
struct WentPatch(BTreeMap<usize, SetEdits>);

impl<'de> Deserialize<'de> for WentPatch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PatchVisitor;

        impl<'de> Visitor<'de> for PatchVisitor {
            type Value = WentPatch;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from documented WENT set names to edits")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut sets = BTreeMap::new();
                while let Some(name) = map.next_key::<String>()? {
                    let edits = map.next_value::<SetEdits>()?;
                    let Some((_, set_index)) = SET_NAMES.iter().find(|(known, _)| *known == name)
                    else {
                        return Err(serde::de::Error::custom(format!("unknown WENT set {name}")));
                    };
                    if sets.insert(*set_index, edits).is_some() {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate or aliased WENT set {name}"
                        )));
                    }
                }
                Ok(WentPatch(sets))
            }
        }

        deserializer.deserialize_map(PatchVisitor)
    }
}

fn read_word(bytes: &[u8], word_offset: usize) -> u32 {
    let offset = word_offset * WORD_BYTES;
    u32::from_le_bytes(
        bytes[offset..offset + WORD_BYTES]
            .try_into()
            .expect("word bounds"),
    )
}

fn parse_set_offsets(original: &[u8]) -> Result<Vec<usize>, ListPatchError> {
    if original.len() < POINTER_TABLE_BYTES || !original.len().is_multiple_of(WORD_BYTES) {
        return Err(ListPatchError::InvalidWentTable(
            "truncated or unaligned pointer table",
        ));
    }
    let total_words = original.len() / WORD_BYTES;
    let mut unique = BTreeSet::new();
    for slot in 0..POINTER_COUNT {
        let pointer = usize::try_from(read_word(original, slot))
            .map_err(|_| ListPatchError::InvalidWentTable("pointer cannot be represented"))?;
        if pointer != 0 {
            if !(POINTER_COUNT..total_words).contains(&pointer) {
                return Err(ListPatchError::InvalidWentTable(
                    "pointer outside the set region",
                ));
            }
            unique.insert(pointer);
        }
    }
    if unique.len() != SET_COUNT {
        return Err(ListPatchError::InvalidWentTable(
            "expected exactly 24 unique weapon sets",
        ));
    }
    let offsets: Vec<_> = unique.into_iter().collect();
    if offsets[0] != POINTER_COUNT {
        return Err(ListPatchError::InvalidWentTable(
            "first set does not follow the pointer table",
        ));
    }
    for (index, offset) in offsets.iter().copied().enumerate() {
        let words = usize::try_from(read_word(original, offset))
            .map_err(|_| ListPatchError::InvalidWentTable("set size cannot be represented"))?;
        if words == 0 {
            return Err(ListPatchError::InvalidWentTable("empty weapon set"));
        }
        let end = offset
            .checked_add(words)
            .ok_or(ListPatchError::InvalidWentTable("set size overflow"))?;
        let expected_end = offsets.get(index + 1).copied().unwrap_or(total_words);
        if end != expected_end {
            return Err(ListPatchError::InvalidWentTable(
                "weapon sets are not contiguous",
            ));
        }
    }
    Ok(offsets)
}

/// Applies bounded YAML edits to the documented KH2 weapon-entity table.
///
/// The 70 pointer slots use four-byte-word offsets and may alias one of 24
/// contiguous weapon sets. Existing values and aliases are preserved. A set
/// may grow only through sequential indexes, after which every affected
/// pointer is rebuilt. The input slice is never modified.
pub fn patch_went_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    cancelled(cancel)?;
    if original.len() > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }
    let offsets = parse_set_offsets(original)?;
    let patch: WentPatch = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidWentPatch(error.to_string()))?;
    if patch.0.is_empty() {
        return Err(ListPatchError::InvalidWentPatch(
            "at least one WENT set is required".into(),
        ));
    }

    let mut output_words = POINTER_COUNT;
    let mut output_set_words = Vec::with_capacity(SET_COUNT);
    for (set_index, offset) in offsets.iter().copied().enumerate() {
        cancelled(cancel)?;
        let existing_words = usize::try_from(read_word(original, offset))
            .map_err(|_| ListPatchError::InvalidWentTable("set size cannot be represented"))?;
        let existing_entries = existing_words - 1;
        let edits = patch.0.get(&set_index);
        if edits.is_some_and(|edits| edits.0.is_empty()) {
            return Err(ListPatchError::InvalidWentPatch(format!(
                "WENT set {} has no edits",
                SET_NAMES
                    .iter()
                    .find(|(_, index)| *index == set_index)
                    .unwrap()
                    .0
            )));
        }
        let new_entries = edits
            .and_then(|edits| edits.0.last_key_value().map(|(index, _)| index + 1))
            .unwrap_or(existing_entries)
            .max(existing_entries);
        if let Some(edits) = edits {
            for (addition, index) in edits
                .0
                .keys()
                .filter(|index| **index >= existing_entries)
                .enumerate()
            {
                if *index != existing_entries + addition {
                    return Err(ListPatchError::InvalidWentPatch(format!(
                        "new indexes in WENT set {} must append sequentially without gaps",
                        SET_NAMES
                            .iter()
                            .find(|(_, index)| *index == set_index)
                            .unwrap()
                            .0
                    )));
                }
            }
        }
        let words = new_entries
            .checked_add(1)
            .ok_or(ListPatchError::InvalidWentTable("set size overflow"))?;
        if words > u32::MAX as usize {
            return Err(ListPatchError::TableTooLarge);
        }
        output_words = output_words
            .checked_add(words)
            .ok_or(ListPatchError::TableTooLarge)?;
        output_set_words.push(words);
    }
    let output_len = output_words
        .checked_mul(WORD_BYTES)
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = original[..POINTER_TABLE_BYTES].to_vec();
    let mut relocated = BTreeMap::new();
    for (set_index, old_offset) in offsets.iter().copied().enumerate() {
        cancelled(cancel)?;
        let old_words = usize::try_from(read_word(original, old_offset))
            .map_err(|_| ListPatchError::InvalidWentTable("set size cannot be represented"))?;
        let new_offset = output.len() / WORD_BYTES;
        relocated.insert(old_offset, new_offset);
        output.extend_from_slice(
            &original[old_offset * WORD_BYTES..(old_offset + old_words) * WORD_BYTES],
        );
        output.resize(
            output.len() + (output_set_words[set_index] - old_words) * WORD_BYTES,
            0,
        );
        write_u32(
            &mut output,
            new_offset * WORD_BYTES,
            output_set_words[set_index] as u32,
        );
        if let Some(edits) = patch.0.get(&set_index) {
            for (index, object_id) in &edits.0 {
                cancelled(cancel)?;
                write_u32(
                    &mut output,
                    (new_offset + 1 + index) * WORD_BYTES,
                    *object_id,
                );
            }
        }
    }
    for slot in 0..POINTER_COUNT {
        let old = usize::try_from(read_word(original, slot))
            .map_err(|_| ListPatchError::InvalidWentTable("pointer cannot be represented"))?;
        if old != 0 {
            let new = relocated
                .get(&old)
                .copied()
                .ok_or(ListPatchError::InvalidWentTable("pointer alias is invalid"))?;
            write_u32(&mut output, slot * WORD_BYTES, new as u32);
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; POINTER_TABLE_BYTES];
        let mut offsets = Vec::new();
        for set in 0..SET_COUNT {
            let offset = bytes.len() / WORD_BYTES;
            offsets.push(offset);
            bytes.extend_from_slice(&2_u32.to_le_bytes());
            bytes.extend_from_slice(&(1000 + set as u32).to_le_bytes());
        }
        for (slot, offset) in offsets.iter().copied().enumerate() {
            write_u32(&mut bytes, slot * WORD_BYTES, offset as u32);
        }
        write_u32(&mut bytes, 69 * WORD_BYTES, offsets[0] as u32);
        bytes
    }

    fn pointers(bytes: &[u8]) -> Vec<usize> {
        (0..POINTER_COUNT)
            .map(|slot| read_word(bytes, slot) as usize)
            .collect()
    }

    #[test]
    fn patches_existing_values_and_relocates_every_alias_after_growth() {
        let original = fixture();
        let output = patch_went_table(
            &original,
            b"Sora:\n  0: 9000\n  1: 9001\nMulan:\n  0: 9010\nGoofyWI:\n  0: 9023\n  1: 9024\n",
            &|| false,
        )
        .unwrap();
        let before = pointers(&original);
        let after = pointers(&output);
        assert_eq!(after[0], POINTER_COUNT);
        assert_eq!(after[69], after[0]);
        assert_eq!(after[1], before[1] + 1);
        assert_eq!(read_word(&output, after[0]), 3);
        assert_eq!(read_word(&output, after[0] + 1), 9000);
        assert_eq!(read_word(&output, after[0] + 2), 9001);
        assert_eq!(read_word(&output, after[9] + 1), 9010);
        assert_eq!(read_word(&output, after[23]), 3);
        assert_eq!(read_word(&output, after[23] + 2), 9024);
    }

    #[test]
    fn supports_the_documented_ping_alias_but_rejects_alias_collisions() {
        let output = patch_went_table(&fixture(), b"Ping:\n  0: 777\n", &|| false).unwrap();
        let offset = pointers(&output)[9];
        assert_eq!(read_word(&output, offset + 1), 777);
        assert!(matches!(
            patch_went_table(&fixture(), b"Mulan:\n  0: 1\nPing:\n  0: 2\n", &|| false),
            Err(ListPatchError::InvalidWentPatch(_))
        ));
    }

    #[test]
    fn rejects_malformed_tables_and_invalid_patches() {
        let complete = fixture();
        for length in 0..complete.len() {
            assert!(matches!(
                patch_went_table(&complete[..length], b"Sora:\n  0: 1\n", &|| false),
                Err(ListPatchError::InvalidWentTable(_))
            ));
        }

        let mut invalid_pointer = fixture();
        write_u32(&mut invalid_pointer, 0, 1);
        let mut missing_set = fixture();
        write_u32(&mut missing_set, 23 * WORD_BYTES, 0);
        let mut gap = fixture();
        let first = pointers(&gap)[0];
        write_u32(&mut gap, first * WORD_BYTES, 1);
        for invalid in [&invalid_pointer, &missing_set, &gap] {
            assert!(matches!(
                patch_went_table(invalid, b"Sora:\n  0: 1\n", &|| false),
                Err(ListPatchError::InvalidWentTable(_))
            ));
        }

        for yaml in [
            "{}",
            "Unknown:\n  0: 1",
            "Sora: {}",
            "Sora:\n  2: 1",
            "Sora:\n  0: 1\n  0: 2",
            "Sora:\n  invalid: 1",
        ] {
            assert!(
                matches!(
                    patch_went_table(&fixture(), yaml.as_bytes(), &|| false),
                    Err(ListPatchError::InvalidWentPatch(_))
                ),
                "{yaml}"
            );
        }

        let mut excessive = String::from("Sora:\n");
        for index in 0..=MAX_PATCH_ENTRIES {
            excessive.push_str(&format!("  {index}: 1\n"));
        }
        assert!(matches!(
            patch_went_table(&fixture(), excessive.as_bytes(), &|| false),
            Err(ListPatchError::InvalidWentPatch(_))
        ));
    }

    #[test]
    fn enforces_bounds_and_cancellation_without_mutating_input() {
        let original = fixture();
        let snapshot = original.clone();
        assert_eq!(
            patch_went_table(&original, b"Sora:\n  0: 1\n", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(original, snapshot);
        assert_eq!(
            patch_went_table(&vec![0; MAX_TABLE_BYTES + 1], b"{}", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_went_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );

        let checks = Cell::new(0_u32);
        let result = patch_went_table(&fixture(), b"Sora:\n  0: 1\n", &|| {
            let next = checks.get() + 1;
            checks.set(next);
            next > 30
        });
        assert_eq!(result, Err(ListPatchError::Cancelled));
    }
}
