use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 128;
const ITEM_COUNT: usize = 32;
const ITEMS_OFFSET: usize = 12;
const PADDING_OFFSET: usize = 76;
const PADDING_BYTES: usize = 52;

type PlayerKey = (u8, u16);

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(
        bytes[offset..offset + 2]
            .try_into()
            .expect("validated record"),
    )
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct PlayerParamsEdit {
    id: u16,
    character: u8,
    #[serde(default)]
    hp: Option<u8>,
    #[serde(default)]
    mp: Option<u8>,
    #[serde(default)]
    ap: Option<u8>,
    #[serde(default)]
    strength: Option<u8>,
    #[serde(default)]
    magic: Option<u8>,
    #[serde(default)]
    defense: Option<u8>,
    #[serde(default)]
    armor_slot_max: Option<u8>,
    #[serde(default)]
    accessory_slot_max: Option<u8>,
    #[serde(default)]
    item_slot_max: Option<u8>,
    #[serde(default)]
    items: Option<Vec<u16>>,
    #[serde(default)]
    padding: Option<Vec<u8>>,
}

impl PlayerParamsEdit {
    const fn key(&self) -> PlayerKey {
        (self.character, self.id)
    }

    fn changes_record(&self) -> bool {
        self.hp.is_some()
            || self.mp.is_some()
            || self.ap.is_some()
            || self.strength.is_some()
            || self.magic.is_some()
            || self.defense.is_some()
            || self.armor_slot_max.is_some()
            || self.accessory_slot_max.is_some()
            || self.item_slot_max.is_some()
            || self.items.is_some()
            || self.padding.is_some()
    }

    fn is_complete(&self) -> bool {
        self.hp.is_some()
            && self.mp.is_some()
            && self.ap.is_some()
            && self.strength.is_some()
            && self.magic.is_some()
            && self.defense.is_some()
            && self.armor_slot_max.is_some()
            && self.accessory_slot_max.is_some()
            && self.item_slot_max.is_some()
            && self
                .items
                .as_ref()
                .is_some_and(|items| items.len() == ITEM_COUNT)
    }

    fn validate(&self) -> Result<(), ListPatchError> {
        let key = self.key();
        if self
            .items
            .as_ref()
            .is_some_and(|items| items.len() != ITEM_COUNT)
        {
            return Err(ListPatchError::InvalidPlayerParamsPatch(format!(
                "player ({}, {}) Items must contain exactly {ITEM_COUNT} values",
                key.0, key.1
            )));
        }
        if self
            .padding
            .as_ref()
            .is_some_and(|padding| padding.len() != PADDING_BYTES)
        {
            return Err(ListPatchError::InvalidPlayerParamsPatch(format!(
                "player ({}, {}) Padding must contain exactly {PADDING_BYTES} bytes",
                key.0, key.1
            )));
        }
        Ok(())
    }
}

/// Applies bounded edits to the KH2 player-parameter table.
///
/// Existing records are selected by `(Character, Id)` and preserve omitted
/// fields and reserved bytes. Complete new records append in key order with
/// zero reserved bytes unless an explicit 52-byte `Padding` value is supplied.
pub fn patch_player_params_table(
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
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidPlayerParamsTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 1 {
        return Err(ListPatchError::InvalidPlayerParamsTable(
            "unexpected file type",
        ));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidPlayerParamsTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidPlayerParamsTable(
            "entry count or trailing data",
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let key = (original[offset + 2], read_u16(original, offset));
        offsets.entry(key).or_insert(offset);
    }

    let edits: Vec<PlayerParamsEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidPlayerParamsPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidPlayerParamsPatch(
            "at least one player edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidPlayerParamsPatch(
            "too many player edits".into(),
        ));
    }

    let mut patches = BTreeMap::new();
    for edit in edits {
        cancelled(cancel)?;
        edit.validate()?;
        let key = edit.key();
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidPlayerParamsPatch(format!(
                "player ({}, {}) does not change any field",
                key.0, key.1
            )));
        }
        if !offsets.contains_key(&key) && !edit.is_complete() {
            return Err(ListPatchError::InvalidPlayerParamsPatch(format!(
                "new player ({}, {}) must declare every data field and exactly {ITEM_COUNT} items",
                key.0, key.1
            )));
        }
        if patches.insert(key, edit).is_some() {
            return Err(ListPatchError::InvalidPlayerParamsPatch(format!(
                "duplicate player key ({}, {})",
                key.0, key.1
            )));
        }
    }

    let additions = patches
        .keys()
        .filter(|key| !offsets.contains_key(key))
        .count();
    let output_count = count
        .checked_add(additions)
        .ok_or(ListPatchError::InvalidPlayerParamsTable("count overflow"))?;
    let output_len = output_count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_count > u32::MAX as usize || output_len > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0_u8; output_len];
    output[..original.len()].copy_from_slice(original);
    write_u32(&mut output, 4, output_count as u32);
    let mut next = original.len();
    for key in patches.keys() {
        if let Entry::Vacant(entry) = offsets.entry(*key) {
            write_u16(&mut output, next, key.1);
            output[next + 2] = key.0;
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for (key, edit) in patches {
        cancelled(cancel)?;
        let offset = offsets[&key];
        for (field_offset, value) in [
            (3, edit.hp),
            (4, edit.mp),
            (5, edit.ap),
            (6, edit.strength),
            (7, edit.magic),
            (8, edit.defense),
            (9, edit.armor_slot_max),
            (10, edit.accessory_slot_max),
            (11, edit.item_slot_max),
        ] {
            if let Some(value) = value {
                output[offset + field_offset] = value;
            }
        }
        if let Some(items) = edit.items {
            for (index, item) in items.into_iter().enumerate() {
                write_u16(&mut output, offset + ITEMS_OFFSET + index * 2, item);
            }
        }
        if let Some(padding) = edit.padding {
            output[offset + PADDING_OFFSET..offset + ENTRY_BYTES].copy_from_slice(&padding);
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(key: PlayerKey, marker: u8) -> [u8; ENTRY_BYTES] {
        let mut record = [marker; ENTRY_BYTES];
        write_u16(&mut record, 0, key.1);
        record[2] = key.0;
        for index in 0..ITEM_COUNT {
            write_u16(&mut record, ITEMS_OFFSET + index * 2, index as u16 + 100);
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
            "- { Id: 7, Character: 1, Items: [1] }",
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
