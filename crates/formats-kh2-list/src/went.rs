//! The objects that each character holds as a weapon.

use std::collections::{BTreeMap, BTreeSet};

use crate::bytes::{cancelled, read_u32, write_u32};
use crate::error::ListPatchError;
use crate::limits::MAX_TABLE_BYTES;
use crate::patch::{UniqueMap, check_edit_count, check_sizes, read_yaml};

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

/// The new objects of each set, by the position of the set in the table.
type SetEdits = BTreeMap<usize, BTreeMap<u32, u32>>;

/// Two names can be the same set, so the names are checked too.
fn read_sets(patch_yaml: &[u8]) -> Result<SetEdits, ListPatchError> {
    let names: UniqueMap<String, UniqueMap<u32, u32>> =
        read_yaml(patch_yaml, ListPatchError::InvalidWentPatch)?;
    let mut sets = BTreeMap::new();
    for (name, UniqueMap(edits)) in names.0 {
        let problem = match SET_NAMES.iter().find(|(known, _)| *known == name) {
            None => format!("unknown WENT set {name}"),
            Some(_) if edits.is_empty() => format!("WENT set {name} has no edits"),
            Some((_, set)) if sets.insert(*set, edits).is_some() => {
                format!("duplicate or aliased WENT set {name}")
            }
            Some(_) => continue,
        };
        return Err(ListPatchError::InvalidWentPatch(problem));
    }
    let count = sets.values().map(BTreeMap::len).sum();
    check_edit_count(count, "WENT", ListPatchError::InvalidWentPatch)?;
    Ok(sets)
}

fn read_word(bytes: &[u8], word: usize) -> usize {
    read_u32(bytes, word * WORD_BYTES) as usize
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
        let pointer = read_word(original, slot);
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
        let words = read_word(original, offset);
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

/// New objects can only go right after the last one.
fn edit_set(objects: &mut Vec<u32>, edits: &BTreeMap<u32, u32>) -> Result<(), ListPatchError> {
    for (index, object) in edits {
        let index = *index as usize;
        if let Some(existing) = objects.get_mut(index) {
            *existing = *object;
        } else if index == objects.len() {
            objects.push(*object);
        } else {
            return Err(ListPatchError::InvalidWentPatch(format!(
                "index {index} would leave a gap in its WENT set"
            )));
        }
    }
    Ok(())
}

/// Changes the weapons of each character.
///
/// Several pointers of the table can lead to the same set. They are written again because
/// a set can grow.
pub fn patch_went_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    check_sizes(original, patch_yaml, cancel)?;
    let offsets = parse_set_offsets(original)?;
    let sets = read_sets(patch_yaml)?;
    let mut output = original[..POINTER_TABLE_BYTES].to_vec();
    let mut moved = BTreeMap::new();
    for (set, offset) in offsets.into_iter().enumerate() {
        cancelled(cancel)?;
        moved.insert(offset, output.len() / WORD_BYTES);
        let mut objects = (1..read_word(original, offset))
            .map(|index| read_u32(original, (offset + index) * WORD_BYTES))
            .collect::<Vec<_>>();
        if let Some(edits) = sets.get(&set) {
            edit_set(&mut objects, edits)?;
        }
        // The size of a set counts its own word.
        output.extend((objects.len() as u32 + 1).to_le_bytes());
        output.extend(objects.into_iter().flat_map(u32::to_le_bytes));
        if output.len() > MAX_TABLE_BYTES {
            return Err(ListPatchError::TableTooLarge);
        }
    }
    for slot in 0..POINTER_COUNT {
        if let Some(offset) = moved.get(&read_word(original, slot)) {
            write_u32(&mut output, slot * WORD_BYTES, *offset as u32);
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::MAX_PATCH_BYTES;
    use crate::limits::MAX_PATCH_ENTRIES;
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
            .map(|slot| read_word(bytes, slot))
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
            next > 10
        });
        assert_eq!(result, Err(ListPatchError::Cancelled));
    }
}
