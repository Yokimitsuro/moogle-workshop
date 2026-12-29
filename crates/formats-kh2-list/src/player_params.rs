//! The first statistics and items of each character.

use serde::Deserialize;

use crate::bytes::{read_u16, write_u16};
use crate::error::ListPatchError;
use crate::records::{RecordEdit, fields, patch_records};

const ENTRY_BYTES: usize = 128;

const ITEM_COUNT: usize = 32;
const PADDING_OFFSET: usize = 76;
const PADDING_BYTES: usize = 52;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct PlayerParamsEdit {
    id: u16,
    character: u8,
    hp: Option<u8>,
    mp: Option<u8>,
    ap: Option<u8>,
    strength: Option<u8>,
    magic: Option<u8>,
    defense: Option<u8>,
    armor_slot_max: Option<u8>,
    accessory_slot_max: Option<u8>,
    item_slot_max: Option<u8>,
    items: Option<Vec<u16>>,
    padding: Option<Vec<u8>>,
}

fields!(PlayerParamsEdit {
    hp: 3,
    mp: 4,
    ap: 5,
    strength: 6,
    magic: 7,
    defense: 8,
    armor_slot_max: 9,
    accessory_slot_max: 10,
    item_slot_max: 11,
});

impl RecordEdit for PlayerParamsEdit {
    type Key = (u8, u16);

    const NAME: &'static str = "player";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const REPEATS_KEYS: bool = true;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidPlayerParamsTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidPlayerParamsPatch;

    fn key(&self) -> Self::Key {
        (self.character, self.id)
    }

    fn read_key(record: &[u8]) -> Self::Key {
        (record[2], read_u16(record, 0))
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        record[2] = key.0;
        write_u16(record, 0, key.1);
    }

    fn check(&self) -> Result<(), String> {
        if self
            .items
            .as_ref()
            .is_some_and(|items| items.len() > ITEM_COUNT)
        {
            return Err(format!("Items cannot have more than {ITEM_COUNT} values"));
        }
        let padding = self.padding.as_deref().unwrap_or_default();
        if !padding.is_empty() && padding.len() != PADDING_BYTES {
            return Err(format!(
                "Padding must be empty or have {PADDING_BYTES} bytes"
            ));
        }
        Ok(())
    }

    fn changes_record(&self) -> bool {
        self.declares_any() || self.items.is_some() || self.padding.is_some()
    }

    fn is_complete(&self) -> bool {
        self.declares_all() && self.items.is_some()
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        if let Some(items) = &self.items {
            // The places without an item are zero.
            let items = items.iter().copied().chain(std::iter::repeat(0));
            for (index, item) in items.take(ITEM_COUNT).enumerate() {
                write_u16(record, 12 + index * 2, item);
            }
        }
        if let Some(padding) = self.padding.as_ref().filter(|bytes| !bytes.is_empty()) {
            record[PADDING_OFFSET..].copy_from_slice(padding);
        }
        Ok(())
    }
}

/// Changes the characters. Records are chosen by `Character` and `Id`; when the table
/// repeats a key, only the first one changes.
pub fn patch_player_params_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<PlayerParamsEdit>(original, patch_yaml, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::write_u32;
    use crate::limits::{MAX_PATCH_BYTES, MAX_TABLE_BYTES};
    use crate::records::HEADER_BYTES;

    fn record(key: (u8, u16), marker: u8) -> [u8; ENTRY_BYTES] {
        let mut record = [marker; ENTRY_BYTES];
        write_u16(&mut record, 0, key.1);
        record[2] = key.0;
        for index in 0..ITEM_COUNT {
            write_u16(&mut record, 12 + index * 2, index as u16 + 100);
        }
        record
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES];
        write_u32(&mut bytes, 0, 1);
        write_u32(&mut bytes, 4, 2);
        bytes.extend_from_slice(&record((1, 7), 0x11));
        bytes.extend_from_slice(&record((2, 8), 0x22));
        bytes
    }

    #[test]
    fn patches_selected_fields_and_preserves_omitted_bytes() {
        let original = fixture();
        let output = patch_player_params_table(
            &original,
            b"- { Id: 7, Character: 1, Ap: 200, Items: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31] }",
            &|| false,
        )
        .unwrap();
        assert_eq!(output[HEADER_BYTES + 5], 200);
        assert_eq!(&output[..HEADER_BYTES + 5], &original[..HEADER_BYTES + 5]);
        assert_eq!(
            &output[HEADER_BYTES + PADDING_OFFSET..HEADER_BYTES + ENTRY_BYTES],
            &original[HEADER_BYTES + PADDING_OFFSET..HEADER_BYTES + ENTRY_BYTES]
        );
    }

    #[test]
    fn appends_complete_records_in_key_order() {
        let items = (0..ITEM_COUNT)
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let complete = |character: u8, id: u16| {
            format!(
                "- {{ Id: {id}, Character: {character}, Hp: 1, Mp: 2, Ap: 3, Strength: 4, Magic: 5, Defense: 6, ArmorSlotMax: 7, AccessorySlotMax: 8, ItemSlotMax: 9, Items: [{items}] }}\n"
            )
        };
        let yaml = format!("{}{}", complete(4, 9), complete(3, 10));
        let output = patch_player_params_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        let first = HEADER_BYTES + 2 * ENTRY_BYTES;
        let second = first + ENTRY_BYTES;
        assert_eq!((output[first + 2], read_u16(&output, first)), (3, 10));
        assert_eq!((output[second + 2], read_u16(&output, second)), (4, 9));
        assert!(
            output[first + PADDING_OFFSET..first + ENTRY_BYTES]
                .iter()
                .all(|byte| *byte == 0)
        );
    }

    #[test]
    fn rejects_malformed_tables_and_edits() {
        let mut wrong_version = fixture();
        write_u32(&mut wrong_version, 0, 2);
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [wrong_version, trailing, fixture()[..20].to_vec()] {
            assert!(matches!(
                patch_player_params_table(&invalid, b"- { Id: 7, Character: 1, Ap: 2 }", &|| false),
                Err(ListPatchError::InvalidPlayerParamsTable(_))
            ));
        }
        for yaml in [
            "[]",
            "- { Id: 7, Character: 1 }",
            "- { Id: 7, Character: 1, Padding: [1] }",
            "- { Id: 9, Character: 9, Hp: 1 }",
            "- { Id: 7, Character: 1, Ap: 2 }\n- { Id: 7, Character: 1, Hp: 3 }",
            "- { Id: 7, Character: 1, Unknown: 2 }",
        ] {
            assert!(matches!(
                patch_player_params_table(&fixture(), yaml.as_bytes(), &|| false),
                Err(ListPatchError::InvalidPlayerParamsPatch(_))
            ));
        }
    }

    #[test]
    fn a_short_list_of_items_empties_the_other_places() {
        let output = patch_player_params_table(
            &fixture(),
            b"- { Id: 7, Character: 1, Items: [5, 6], Padding: [] }",
            &|| false,
        )
        .unwrap();
        let items = &output[HEADER_BYTES + 12..HEADER_BYTES + PADDING_OFFSET];
        assert_eq!(&items[..4], &[5, 0, 6, 0]);
        assert!(items[4..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn duplicate_keys_are_valid_and_only_the_first_match_is_patched() {
        let mut original = fixture();
        original[HEADER_BYTES + ENTRY_BYTES..HEADER_BYTES + ENTRY_BYTES + 3]
            .copy_from_slice(&[7, 0, 1]);
        let output =
            patch_player_params_table(&original, b"- { Id: 7, Character: 1, Ap: 200 }", &|| false)
                .unwrap();
        assert_eq!(output[HEADER_BYTES + 5], 200);
        assert_eq!(
            output[HEADER_BYTES + ENTRY_BYTES + 5],
            original[HEADER_BYTES + ENTRY_BYTES + 5]
        );
    }

    #[test]
    fn enforces_limits_and_cancellation_without_mutating_input() {
        let original = fixture();
        let snapshot = original.clone();
        assert_eq!(
            patch_player_params_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_player_params_table(&original, &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        assert_eq!(
            patch_player_params_table(&original, b"- { Id: 7, Character: 1, Ap: 2 }", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(original, snapshot);
    }
}
