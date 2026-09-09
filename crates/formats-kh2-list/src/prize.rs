use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 24;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct PrizeEdit {
    id: u16,
    #[serde(default)]
    small_hp_orbs: Option<u8>,
    #[serde(default)]
    big_hp_orbs: Option<u8>,
    #[serde(default)]
    big_money_orbs: Option<u8>,
    #[serde(default)]
    medium_money_orbs: Option<u8>,
    #[serde(default)]
    small_money_orbs: Option<u8>,
    #[serde(default)]
    small_mp_orbs: Option<u8>,
    #[serde(default)]
    big_mp_orbs: Option<u8>,
    #[serde(default)]
    small_drive_orbs: Option<u8>,
    #[serde(default)]
    big_drive_orbs: Option<u8>,
    #[serde(default)]
    item1: Option<u16>,
    #[serde(default)]
    item1_percentage: Option<i16>,
    #[serde(default)]
    item2: Option<u16>,
    #[serde(default)]
    item2_percentage: Option<i16>,
    #[serde(default)]
    item3: Option<u16>,
    #[serde(default)]
    item3_percentage: Option<i16>,
}

impl PrizeEdit {
    fn changes_record(&self) -> bool {
        self.small_hp_orbs.is_some()
            || self.big_hp_orbs.is_some()
            || self.big_money_orbs.is_some()
            || self.medium_money_orbs.is_some()
            || self.small_money_orbs.is_some()
            || self.small_mp_orbs.is_some()
            || self.big_mp_orbs.is_some()
            || self.small_drive_orbs.is_some()
            || self.big_drive_orbs.is_some()
            || self.item1.is_some()
            || self.item1_percentage.is_some()
            || self.item2.is_some()
            || self.item2_percentage.is_some()
            || self.item3.is_some()
            || self.item3_percentage.is_some()
    }

    fn is_complete(&self) -> bool {
        self.small_hp_orbs.is_some()
            && self.big_hp_orbs.is_some()
            && self.big_money_orbs.is_some()
            && self.medium_money_orbs.is_some()
            && self.small_money_orbs.is_some()
            && self.small_mp_orbs.is_some()
            && self.big_mp_orbs.is_some()
            && self.small_drive_orbs.is_some()
            && self.big_drive_orbs.is_some()
            && self.item1.is_some()
            && self.item1_percentage.is_some()
            && self.item2.is_some()
            && self.item2_percentage.is_some()
            && self.item3.is_some()
            && self.item3_percentage.is_some()
    }
}

/// Applies bounded partial edits to the documented KH2 prize/drop table.
///
/// Existing records retain their order, padding, and undeclared fields. A new
/// ID must declare every documented value and is appended in ascending ID order.
pub fn patch_prize_table(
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
        return Err(ListPatchError::InvalidPrizeTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 2 {
        return Err(ListPatchError::InvalidPrizeTable("unexpected file type"));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidPrizeTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidPrizeTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<PrizeEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidPrizePatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidPrizePatch(
            "at least one prize edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidPrizePatch(
            "too many prize edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let id = u16::from_le_bytes(original[offset..offset + 2].try_into().expect("record"));
        if offsets.insert(id, offset).is_some() {
            return Err(ListPatchError::InvalidPrizeTable("duplicate prize id"));
        }
    }

    let mut patch_ids = BTreeMap::new();
    for edit in edits {
        cancelled(cancel)?;
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidPrizePatch(format!(
                "prize {} does not change any field",
                edit.id
            )));
        }
        if !offsets.contains_key(&edit.id) && !edit.is_complete() {
            return Err(ListPatchError::InvalidPrizePatch(format!(
                "new prize {} must declare every field",
                edit.id
            )));
        }
        let id = edit.id;
        if patch_ids.insert(id, edit).is_some() {
            return Err(ListPatchError::InvalidPrizePatch(format!(
                "duplicate prize id {id}"
            )));
        }
    }

    let added = patch_ids
        .keys()
        .filter(|id| !offsets.contains_key(id))
        .count();
    let output_count = count
        .checked_add(added)
        .ok_or(ListPatchError::InvalidPrizeTable("count overflow"))?;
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
    for id in patch_ids.keys() {
        if let Entry::Vacant(entry) = offsets.entry(*id) {
            write_u16(&mut output, next, *id);
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for (id, edit) in patch_ids {
        cancelled(cancel)?;
        let offset = offsets[&id];
        for (field_offset, value) in [
            (2, edit.small_hp_orbs),
            (3, edit.big_hp_orbs),
            (4, edit.big_money_orbs),
            (5, edit.medium_money_orbs),
            (6, edit.small_money_orbs),
            (7, edit.small_mp_orbs),
            (8, edit.big_mp_orbs),
            (9, edit.small_drive_orbs),
            (10, edit.big_drive_orbs),
        ] {
            if let Some(value) = value {
                output[offset + field_offset] = value;
            }
        }
        for (field_offset, value) in [(12, edit.item1), (16, edit.item2), (20, edit.item3)] {
            if let Some(value) = value {
                write_u16(&mut output, offset + field_offset, value);
            }
        }
        for (field_offset, value) in [
            (14, edit.item1_percentage),
            (18, edit.item2_percentage),
            (22, edit.item3_percentage),
        ] {
            if let Some(value) = value {
                output[offset + field_offset..offset + field_offset + 2]
                    .copy_from_slice(&value.to_le_bytes());
            }
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES + ENTRY_BYTES * 2];
        write_u32(&mut bytes, 0, 2);
        write_u32(&mut bytes, 4, 2);
        write_u16(&mut bytes, 8, 1);
        bytes[10..19].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9]);
        bytes[19] = 0xaa;
        write_u16(&mut bytes, 20, 100);
        bytes[22..24].copy_from_slice(&25_i16.to_le_bytes());
        write_u16(&mut bytes, 24, 101);
        bytes[26..28].copy_from_slice(&50_i16.to_le_bytes());
        write_u16(&mut bytes, 28, 102);
        bytes[30..32].copy_from_slice(&75_i16.to_le_bytes());
        write_u16(&mut bytes, 32, 2);
        bytes
    }

    #[test]
    fn patches_existing_records_and_preserves_undeclared_bytes() {
        let original = fixture();
        let output = patch_prize_table(
            &original,
            b"- Id: 1\n  BigHpOrbs: 20\n  Item2: 999\n  Item3Percentage: -5\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(output.len(), original.len());
        assert_eq!(output[11], 20);
        assert_eq!(u16::from_le_bytes(output[24..26].try_into().unwrap()), 999);
        assert_eq!(i16::from_le_bytes(output[30..32].try_into().unwrap()), -5);
        assert_eq!(output[19], 0xaa);
        assert_eq!(&output[10..11], &original[10..11]);
    }

    #[test]
    fn appends_complete_new_records_in_id_order() {
        const FIELDS: &str = "SmallHpOrbs: 1, BigHpOrbs: 2, BigMoneyOrbs: 3, MediumMoneyOrbs: 4, SmallMoneyOrbs: 5, SmallMpOrbs: 6, BigMpOrbs: 7, SmallDriveOrbs: 8, BigDriveOrbs: 9, Item1: 10, Item1Percentage: 11, Item2: 12, Item2Percentage: 13, Item3: 14, Item3Percentage: 15";
        let yaml = format!("- {{ Id: 4, {FIELDS} }}\n- {{ Id: 3, {FIELDS} }}\n");
        let output = patch_prize_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        assert_eq!(u16::from_le_bytes(output[56..58].try_into().unwrap()), 3);
        assert_eq!(u16::from_le_bytes(output[80..82].try_into().unwrap()), 4);
        assert_eq!(output[67], 0);
    }

    #[test]
    fn rejects_invalid_inputs_and_observes_limits_and_cancellation() {
        let mut wrong_type = fixture();
        wrong_type[0] = 1;
        let mut duplicate = fixture();
        duplicate[32..34].copy_from_slice(&1_u16.to_le_bytes());
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [wrong_type, duplicate, fixture()[..55].to_vec(), trailing] {
            assert!(matches!(
                patch_prize_table(&invalid, b"- { Id: 1, BigHpOrbs: 2 }", &|| false),
                Err(ListPatchError::InvalidPrizeTable(_))
            ));
        }
        for yaml in [
            b"[]".as_slice(),
            b"- { Id: 1 }".as_slice(),
            b"- { Id: 3, BigHpOrbs: 2 }".as_slice(),
            b"- { Id: 1, BigHpOrbs: 2 }\n- { Id: 1, Item1: 3 }".as_slice(),
            b"- { Id: 1, Extra: 2 }".as_slice(),
            b"- { Id: 1, BigHpOrbs: 256 }".as_slice(),
        ] {
            assert!(matches!(
                patch_prize_table(&fixture(), yaml, &|| false),
                Err(ListPatchError::InvalidPrizePatch(_))
            ));
        }
        assert_eq!(
            patch_prize_table(&fixture(), b"- { Id: 1, BigHpOrbs: 2 }", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_prize_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_prize_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
    }
}
