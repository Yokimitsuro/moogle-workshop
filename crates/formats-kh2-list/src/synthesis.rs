use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

const HEADER_BYTES: usize = 16;
const VERSION: u32 = 2;
const RECIPE_MAGIC: u32 = 0x4552_494d;
const CONDITION_MAGIC: u32 = 0x4f43_494d;
const LEVEL_MAGIC: u32 = 0x564c_494d;
const RECIPE_BYTES: usize = 32;
const CONDITION_BYTES: usize = 12;
const LEVEL_BYTES: usize = 12;

#[derive(Debug, Clone, Copy, Deserialize)]
enum UnlockName {
    Recipe,
    FreeDevelopment1,
    FreeDevelopment2,
    FreeDevelopment3,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
enum UnlockValue {
    Named(UnlockName),
    Numeric(u8),
}

impl Default for UnlockValue {
    fn default() -> Self {
        Self::Named(UnlockName::Recipe)
    }
}

impl UnlockValue {
    fn value(self) -> Result<u8, ListPatchError> {
        match self {
            Self::Named(UnlockName::Recipe) | Self::Numeric(0) => Ok(0),
            Self::Named(UnlockName::FreeDevelopment1) | Self::Numeric(1) => Ok(1),
            Self::Named(UnlockName::FreeDevelopment2) | Self::Numeric(2) => Ok(2),
            Self::Named(UnlockName::FreeDevelopment3) | Self::Numeric(3) => Ok(3),
            Self::Numeric(value) => Err(ListPatchError::InvalidSynthesisPatch(format!(
                "unknown synthesis unlock value {value}"
            ))),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct RecipeEdit {
    id: u16,
    #[serde(default)]
    unlock: UnlockValue,
    #[serde(default)]
    rank: u8,
    #[serde(default)]
    item: u16,
    #[serde(default)]
    upgraded_item: u16,
    #[serde(default)]
    ingredient1: u16,
    #[serde(default)]
    ingredient1_amount: u16,
    #[serde(default)]
    ingredient2: u16,
    #[serde(default)]
    ingredient2_amount: u16,
    #[serde(default)]
    ingredient3: u16,
    #[serde(default)]
    ingredient3_amount: u16,
    #[serde(default)]
    ingredient4: u16,
    #[serde(default)]
    ingredient4_amount: u16,
    #[serde(default)]
    ingredient5: u16,
    #[serde(default)]
    ingredient5_amount: u16,
    #[serde(default)]
    ingredient6: u16,
    #[serde(default)]
    ingredient6_amount: u16,
}

impl RecipeEdit {
    fn encode(&self) -> Result<[u8; RECIPE_BYTES], ListPatchError> {
        let mut bytes = [0_u8; RECIPE_BYTES];
        write_u16(&mut bytes, 0, self.id);
        bytes[2] = self.unlock.value()?;
        bytes[3] = self.rank;
        for (offset, value) in [
            (4, self.item),
            (6, self.upgraded_item),
            (8, self.ingredient1),
            (10, self.ingredient1_amount),
            (12, self.ingredient2),
            (14, self.ingredient2_amount),
            (16, self.ingredient3),
            (18, self.ingredient3_amount),
            (20, self.ingredient4),
            (22, self.ingredient4_amount),
            (24, self.ingredient5),
            (26, self.ingredient5_amount),
            (28, self.ingredient6),
            (30, self.ingredient6_amount),
        ] {
            write_u16(&mut bytes, offset, value);
        }
        Ok(bytes)
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum RewardName {
    Item,
    ShopUpgrade,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
enum RewardValue {
    Named(RewardName),
    Numeric(u8),
}

impl Default for RewardValue {
    fn default() -> Self {
        Self::Named(RewardName::Item)
    }
}

impl RewardValue {
    fn value(self) -> Result<u8, ListPatchError> {
        match self {
            Self::Named(RewardName::Item) | Self::Numeric(0) => Ok(0),
            Self::Named(RewardName::ShopUpgrade) | Self::Numeric(1) => Ok(1),
            Self::Numeric(value) => Err(ListPatchError::InvalidSynthesisPatch(format!(
                "unknown synthesis reward value {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum CollectionName {
    Stack,
    Unique,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
enum CollectionValue {
    Named(CollectionName),
    Numeric(u8),
}

impl Default for CollectionValue {
    fn default() -> Self {
        Self::Named(CollectionName::Stack)
    }
}

impl CollectionValue {
    fn value(self) -> Result<u8, ListPatchError> {
        match self {
            Self::Named(CollectionName::Stack) | Self::Numeric(0) => Ok(0),
            Self::Named(CollectionName::Unique) | Self::Numeric(1) => Ok(1),
            Self::Numeric(value) => Err(ListPatchError::InvalidSynthesisPatch(format!(
                "unknown synthesis collection value {value}"
            ))),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ConditionEdit {
    text_id: u16,
    #[serde(default)]
    reward: i16,
    #[serde(default, rename = "Type")]
    reward_type: RewardValue,
    #[serde(default)]
    material_type: u8,
    #[serde(default)]
    material_rank: u8,
    #[serde(default)]
    item_collect: CollectionValue,
    #[serde(default)]
    count: i16,
    #[serde(default)]
    shop_unlock: i16,
}

impl ConditionEdit {
    fn encode(&self) -> Result<[u8; CONDITION_BYTES], ListPatchError> {
        let mut bytes = [0_u8; CONDITION_BYTES];
        write_u16(&mut bytes, 0, self.text_id);
        bytes[2..4].copy_from_slice(&self.reward.to_le_bytes());
        bytes[4] = self.reward_type.value()?;
        bytes[5] = self.material_type;
        bytes[6] = self.material_rank;
        bytes[7] = self.item_collect.value()?;
        bytes[8..10].copy_from_slice(&self.count.to_le_bytes());
        bytes[10..12].copy_from_slice(&self.shop_unlock.to_le_bytes());
        Ok(bytes)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct LevelEdit {
    title: u16,
    #[serde(default)]
    stat: u16,
    #[serde(default)]
    enable: i16,
    #[serde(default)]
    padding: u16,
    #[serde(default)]
    exp: i32,
}

impl LevelEdit {
    fn encode(&self) -> [u8; LEVEL_BYTES] {
        let mut bytes = [0_u8; LEVEL_BYTES];
        write_u16(&mut bytes, 0, self.title);
        write_u16(&mut bytes, 2, self.stat);
        bytes[4..6].copy_from_slice(&self.enable.to_le_bytes());
        write_u16(&mut bytes, 6, self.padding);
        bytes[8..12].copy_from_slice(&self.exp.to_le_bytes());
        bytes
    }
}

fn validate_table(
    original: &[u8],
    magic: u32,
    entry_bytes: usize,
    cancel: &impl Fn() -> bool,
) -> Result<(usize, BTreeMap<u16, usize>), ListPatchError> {
    cancelled(cancel)?;
    if original.len() > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidSynthesisTable("truncated header"));
    }
    if u32::from_le_bytes(original[0..4].try_into().expect("fixed header")) != magic {
        return Err(ListPatchError::InvalidSynthesisTable("unexpected magic"));
    }
    if u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) != VERSION {
        return Err(ListPatchError::InvalidSynthesisTable("unsupported version"));
    }
    let signed_count = i32::from_le_bytes(original[8..12].try_into().expect("fixed header"));
    let count = usize::try_from(signed_count)
        .map_err(|_| ListPatchError::InvalidSynthesisTable("negative entry count"))?;
    if u32::from_le_bytes(original[12..16].try_into().expect("fixed header")) != 0 {
        return Err(ListPatchError::InvalidSynthesisTable(
            "nonzero header padding",
        ));
    }
    let expected = count
        .checked_mul(entry_bytes)
        .and_then(|size| size.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidSynthesisTable("length overflow"))?;
    if expected != original.len() {
        return Err(ListPatchError::InvalidSynthesisTable(
            "entry count or trailing data",
        ));
    }
    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * entry_bytes;
        let key = u16::from_le_bytes(original[offset..offset + 2].try_into().expect("record"));
        if offsets.insert(key, offset).is_some() {
            return Err(ListPatchError::InvalidSynthesisTable(
                "duplicate record key",
            ));
        }
    }
    Ok((count, offsets))
}

fn prepare_patch<T: for<'de> Deserialize<'de>>(
    patch_yaml: &[u8],
) -> Result<Vec<T>, ListPatchError> {
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }
    let edits: Vec<T> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidSynthesisPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidSynthesisPatch(
            "at least one synthesis edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidSynthesisPatch(
            "too many synthesis edits".into(),
        ));
    }
    Ok(edits)
}

fn apply_records<const N: usize>(
    original: &[u8],
    count: usize,
    mut offsets: BTreeMap<u16, usize>,
    records: impl IntoIterator<Item = Result<(u16, [u8; N]), ListPatchError>>,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    let mut output = original.to_vec();
    let mut seen = BTreeSet::new();
    let mut output_count = count;
    for record in records {
        cancelled(cancel)?;
        let (key, bytes) = record?;
        if !seen.insert(key) {
            return Err(ListPatchError::InvalidSynthesisPatch(format!(
                "duplicate synthesis key {key}"
            )));
        }
        let offset = match offsets.entry(key) {
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => {
                let offset = output.len();
                let new_len = offset.checked_add(N).ok_or(ListPatchError::TableTooLarge)?;
                if new_len > MAX_TABLE_BYTES {
                    return Err(ListPatchError::TableTooLarge);
                }
                output.resize(new_len, 0);
                output_count = output_count
                    .checked_add(1)
                    .ok_or(ListPatchError::InvalidSynthesisTable("count overflow"))?;
                if output_count > i32::MAX as usize {
                    return Err(ListPatchError::InvalidSynthesisTable("count overflow"));
                }
                entry.insert(offset);
                offset
            }
        };
        output[offset..offset + N].copy_from_slice(&bytes);
    }
    write_u32(&mut output, 8, output_count as u32);
    cancelled(cancel)?;
    Ok(output)
}

/// Replaces synthesis recipe records by `Id` and appends new records.
///
/// Each YAML item is a complete replacement. Omitted non-key fields use the
/// documented zero/default value, matching the established recipe format.
pub fn patch_synthesis_recipe_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    let (count, offsets) = validate_table(original, RECIPE_MAGIC, RECIPE_BYTES, cancel)?;
    let edits = prepare_patch::<RecipeEdit>(patch_yaml)?;
    apply_records(
        original,
        count,
        offsets,
        edits
            .into_iter()
            .map(|edit| edit.encode().map(|bytes| (edit.id, bytes))),
        cancel,
    )
}

/// Replaces synthesis condition records by `TextId` and appends new records.
pub fn patch_synthesis_condition_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    let (count, offsets) = validate_table(original, CONDITION_MAGIC, CONDITION_BYTES, cancel)?;
    let edits = prepare_patch::<ConditionEdit>(patch_yaml)?;
    apply_records(
        original,
        count,
        offsets,
        edits
            .into_iter()
            .map(|edit| edit.encode().map(|bytes| (edit.text_id, bytes))),
        cancel,
    )
}

/// Replaces synthesis level records by `Title` and appends new records.
pub fn patch_synthesis_level_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    let (count, offsets) = validate_table(original, LEVEL_MAGIC, LEVEL_BYTES, cancel)?;
    let edits = prepare_patch::<LevelEdit>(patch_yaml)?;
    apply_records(
        original,
        count,
        offsets,
        edits.into_iter().map(|edit| {
            let key = edit.title;
            Ok((key, edit.encode()))
        }),
        cancel,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(magic: u32, entry_bytes: usize, records: &[[u8; RECIPE_BYTES]]) -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES + entry_bytes * records.len()];
        write_u32(&mut bytes, 0, magic);
        write_u32(&mut bytes, 4, VERSION);
        write_u32(&mut bytes, 8, records.len() as u32);
        for (index, record) in records.iter().enumerate() {
            let start = HEADER_BYTES + index * entry_bytes;
            bytes[start..start + entry_bytes].copy_from_slice(&record[..entry_bytes]);
        }
        bytes
    }

    #[test]
    fn recipe_replaces_a_complete_record_and_appends_in_source_order() {
        let mut first = [0xaa; RECIPE_BYTES];
        write_u16(&mut first, 0, 7);
        let original = fixture(RECIPE_MAGIC, RECIPE_BYTES, &[first]);
        let output = patch_synthesis_recipe_table(
            &original,
            b"- { Id: 9, Unlock: FreeDevelopment2, Rank: 3, Item: 100, Ingredient1: 200, Ingredient1Amount: 4 }\n- { Id: 7, Rank: 5 }\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(u32::from_le_bytes(output[8..12].try_into().unwrap()), 2);
        assert_eq!(&output[16..18], &7_u16.to_le_bytes());
        assert_eq!(output[18], 0);
        assert_eq!(output[19], 5);
        assert!(output[20..48].iter().all(|byte| *byte == 0));
        assert_eq!(&output[48..50], &9_u16.to_le_bytes());
        assert_eq!(output[50], 2);
        assert_eq!(output[51], 3);
        assert_eq!(&output[52..54], &100_u16.to_le_bytes());
        assert_eq!(&output[56..58], &200_u16.to_le_bytes());
        assert_eq!(&output[58..60], &4_u16.to_le_bytes());
    }

    #[test]
    fn condition_accepts_named_and_numeric_enums() {
        let mut first = [0_u8; RECIPE_BYTES];
        write_u16(&mut first, 0, 1);
        let original = fixture(CONDITION_MAGIC, CONDITION_BYTES, &[first]);
        let output = patch_synthesis_condition_table(
            &original,
            b"- { TextId: 1, Reward: -5, Type: ShopUpgrade, MaterialType: 2, MaterialRank: 3, ItemCollect: Unique, Count: 4, ShopUnlock: 5 }\n- { TextId: 2, Type: 0, ItemCollect: 0 }\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(u32::from_le_bytes(output[8..12].try_into().unwrap()), 2);
        assert_eq!(&output[18..20], &(-5_i16).to_le_bytes());
        assert_eq!(&output[20..24], &[1, 2, 3, 1]);
        assert_eq!(&output[24..26], &4_i16.to_le_bytes());
        assert_eq!(&output[26..28], &5_i16.to_le_bytes());
        assert_eq!(&output[28..30], &2_u16.to_le_bytes());
    }

    #[test]
    fn level_replaces_and_appends_records() {
        let mut first = [0_u8; RECIPE_BYTES];
        write_u16(&mut first, 0, 10);
        let original = fixture(LEVEL_MAGIC, LEVEL_BYTES, &[first]);
        let output = patch_synthesis_level_table(
            &original,
            b"- { Title: 10, Stat: 11, Enable: -1, Padding: 12, Exp: 1300 }\n- { Title: 20, Exp: 2500 }\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(u32::from_le_bytes(output[8..12].try_into().unwrap()), 2);
        assert_eq!(&output[16..18], &10_u16.to_le_bytes());
        assert_eq!(&output[18..20], &11_u16.to_le_bytes());
        assert_eq!(&output[20..22], &(-1_i16).to_le_bytes());
        assert_eq!(&output[22..24], &12_u16.to_le_bytes());
        assert_eq!(&output[24..28], &1300_i32.to_le_bytes());
        assert_eq!(&output[28..30], &20_u16.to_le_bytes());
        assert_eq!(&output[36..40], &2500_i32.to_le_bytes());
    }

    #[test]
    fn rejects_malformed_tables_and_ambiguous_patches() {
        let mut record = [0_u8; RECIPE_BYTES];
        write_u16(&mut record, 0, 1);
        let valid = fixture(RECIPE_MAGIC, RECIPE_BYTES, &[record]);
        let mut wrong_magic = valid.clone();
        wrong_magic[0] ^= 1;
        let mut wrong_version = valid.clone();
        write_u32(&mut wrong_version, 4, 3);
        let mut negative_count = valid.clone();
        negative_count[8..12].copy_from_slice(&(-1_i32).to_le_bytes());
        let mut padding = valid.clone();
        write_u32(&mut padding, 12, 1);
        let mut trailing = valid.clone();
        trailing.push(0);
        let duplicate_table = fixture(RECIPE_MAGIC, RECIPE_BYTES, &[record, record]);
        for invalid in [
            wrong_magic,
            wrong_version,
            negative_count,
            padding,
            trailing,
            duplicate_table,
            valid[..15].to_vec(),
        ] {
            assert!(matches!(
                patch_synthesis_recipe_table(&invalid, b"- { Id: 1 }", &|| false),
                Err(ListPatchError::InvalidSynthesisTable(_))
            ));
        }
        for yaml in [
            b"[]".as_slice(),
            b"- { Rank: 2 }".as_slice(),
            b"- { Id: 1, Extra: 2 }".as_slice(),
            b"- { Id: 1, Unlock: 4 }".as_slice(),
            b"- { Id: 1 }\n- { Id: 1, Rank: 2 }".as_slice(),
        ] {
            assert!(matches!(
                patch_synthesis_recipe_table(&valid, yaml, &|| false),
                Err(ListPatchError::InvalidSynthesisPatch(_))
            ));
        }
    }

    #[test]
    fn observes_size_limits_and_cancellation() {
        let record = [0_u8; RECIPE_BYTES];
        let original = fixture(RECIPE_MAGIC, RECIPE_BYTES, &[record]);
        assert_eq!(
            patch_synthesis_recipe_table(&original, b"- { Id: 0 }", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_synthesis_recipe_table(&vec![0; MAX_TABLE_BYTES + 1], b"- { Id: 0 }", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_synthesis_recipe_table(&original, &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
    }
}
