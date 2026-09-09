use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
};
use serde::Deserialize;
use std::collections::BTreeSet;

const ENTRY_BYTES: usize = 4;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct PlaceEdit {
    #[serde(default)]
    index: usize,
    message_id: u16,
    #[serde(default)]
    padding: u16,
}

/// Applies complete indexed records to one world entry from a KH2 place BAR.
///
/// Place records are four-byte pairs containing a message identifier and a
/// reserved value. Existing records are replaced in place. Higher indexes
/// extend the table with zero records, matching the documented declarative
/// format while keeping the borrowed input immutable.
pub fn patch_place_table(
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
    if !original.len().is_multiple_of(ENTRY_BYTES) {
        return Err(ListPatchError::InvalidPlaceTable(
            "table length is not a multiple of four bytes",
        ));
    }

    let edits: Vec<PlaceEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidPlacePatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidPlacePatch(
            "at least one place edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidPlacePatch(
            "too many place edits".into(),
        ));
    }

    let mut indexes = BTreeSet::new();
    for edit in &edits {
        cancelled(cancel)?;
        if !indexes.insert(edit.index) {
            return Err(ListPatchError::InvalidPlacePatch(format!(
                "duplicate place index {}",
                edit.index
            )));
        }
    }

    let existing_count = original.len() / ENTRY_BYTES;
    let output_count = edits
        .iter()
        .map(|edit| edit.index.saturating_add(1))
        .max()
        .unwrap_or(existing_count)
        .max(existing_count);
    let output_len = output_count
        .checked_mul(ENTRY_BYTES)
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = original.to_vec();
    output.resize(output_len, 0);
    for edit in edits {
        cancelled(cancel)?;
        let offset = edit.index * ENTRY_BYTES;
        write_u16(&mut output, offset, edit.message_id);
        write_u16(&mut output, offset + 2, edit.padding);
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn record(message_id: u16, padding: u16) -> [u8; ENTRY_BYTES] {
        let mut bytes = [0_u8; ENTRY_BYTES];
        write_u16(&mut bytes, 0, message_id);
        write_u16(&mut bytes, 2, padding);
        bytes
    }

    #[test]
    fn replaces_existing_records_and_preserves_unselected_bytes() {
        let original = [record(100, 1), record(200, 2)].concat();
        let output = patch_place_table(
            &original,
            b"- Index: 1\n  MessageId: 999\n  Padding: 7\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(&output[..ENTRY_BYTES], &original[..ENTRY_BYTES]);
        assert_eq!(&output[ENTRY_BYTES..], &record(999, 7));
    }

    #[test]
    fn defaults_the_legacy_index_and_padding_and_can_grow_with_zero_records() {
        let original = record(100, 1);
        let first = patch_place_table(&original, b"- MessageId: 321\n", &|| false).unwrap();
        assert_eq!(first, record(321, 0));

        let output = patch_place_table(
            &original,
            b"- Index: 3\n  MessageId: 456\n  Padding: 8\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(output.len(), ENTRY_BYTES * 4);
        assert_eq!(&output[..ENTRY_BYTES], &original);
        assert!(
            output[ENTRY_BYTES..ENTRY_BYTES * 3]
                .iter()
                .all(|byte| *byte == 0)
        );
        assert_eq!(&output[ENTRY_BYTES * 3..], &record(456, 8));
    }

    #[test]
    fn rejects_invalid_tables_and_declarative_edits() {
        assert!(matches!(
            patch_place_table(&[0; 3], b"- MessageId: 1\n", &|| false),
            Err(ListPatchError::InvalidPlaceTable(_))
        ));
        let original = record(1, 0);
        for yaml in [
            "[]",
            "- Index: 0\n  Padding: 1\n",
            "- Index: 0\n  MessageId: 1\n  Unknown: 2\n",
            "- Index: 0\n  MessageId: 1\n- Index: 0\n  MessageId: 2\n",
            "- Index: -1\n  MessageId: 1\n",
        ] {
            assert!(
                matches!(
                    patch_place_table(&original, yaml.as_bytes(), &|| false),
                    Err(ListPatchError::InvalidPlacePatch(_))
                ),
                "{yaml}"
            );
        }
    }

    #[test]
    fn enforces_bounds_and_cancellation_without_mutating_input() {
        let original = record(1, 0);
        let snapshot = original;
        assert_eq!(
            patch_place_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_place_table(&original, &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        assert_eq!(
            patch_place_table(&original, b"- MessageId: 2\n", &|| true),
            Err(ListPatchError::Cancelled)
        );

        let checks = Cell::new(0_u8);
        let result = patch_place_table(
            &original,
            b"- Index: 1\n  MessageId: 2\n- Index: 2\n  MessageId: 3\n",
            &|| {
                let next = checks.get() + 1;
                checks.set(next);
                next >= 4
            },
        );
        assert_eq!(result, Err(ListPatchError::Cancelled));
        assert_eq!(original, snapshot);

        let excessive_index = format!(
            "- Index: {}\n  MessageId: 1\n",
            MAX_TABLE_BYTES / ENTRY_BYTES + 1
        );
        assert_eq!(
            patch_place_table(&original, excessive_index.as_bytes(), &|| false),
            Err(ListPatchError::TableTooLarge)
        );
    }
}
