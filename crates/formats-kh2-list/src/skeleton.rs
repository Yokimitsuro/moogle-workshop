use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 8;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SkeletonEdit {
    character_id: u32,
    #[serde(default)]
    bone1: Option<u16>,
    #[serde(default)]
    bone2: Option<u16>,
}

impl SkeletonEdit {
    fn changes_record(&self) -> bool {
        self.bone1.is_some() || self.bone2.is_some()
    }
}

/// Applies bounded, partial YAML edits to a documented KH2 skeleton table.
/// Existing records retain their order and undeclared bytes. New character IDs
/// are appended in source order and must declare both bone numbers.
pub fn patch_skeleton_table(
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
        return Err(ListPatchError::InvalidSkeletonTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 1 {
        return Err(ListPatchError::InvalidSkeletonTable("unexpected file type"));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidSkeletonTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidSkeletonTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<SkeletonEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidSkeletonPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidSkeletonPatch(
            "at least one skeleton edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidSkeletonPatch(
            "too many skeleton edits".into(),
        ));
    }
    let mut patch_ids = BTreeSet::new();
    for edit in &edits {
        if !patch_ids.insert(edit.character_id) {
            return Err(ListPatchError::InvalidSkeletonPatch(format!(
                "duplicate character id {}",
                edit.character_id
            )));
        }
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidSkeletonPatch(format!(
                "character id {} does not change any field",
                edit.character_id
            )));
        }
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let id = u32::from_le_bytes(original[offset..offset + 4].try_into().expect("record"));
        if offsets.insert(id, offset).is_some() {
            return Err(ListPatchError::InvalidSkeletonTable(
                "duplicate character id",
            ));
        }
    }
    for edit in &edits {
        if !offsets.contains_key(&edit.character_id)
            && (edit.bone1.is_none() || edit.bone2.is_none())
        {
            return Err(ListPatchError::InvalidSkeletonPatch(format!(
                "new character id {} must declare Bone1 and Bone2",
                edit.character_id
            )));
        }
    }

    let added = edits
        .iter()
        .filter(|edit| !offsets.contains_key(&edit.character_id))
        .count();
    let output_count = count
        .checked_add(added)
        .ok_or(ListPatchError::InvalidSkeletonTable("count overflow"))?;
    let output_len = output_count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES || output_count > u32::MAX as usize {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0; output_len];
    output[..original.len()].copy_from_slice(original);
    write_u32(&mut output, 4, output_count as u32);
    let mut next = original.len();
    for edit in &edits {
        if let Entry::Vacant(entry) = offsets.entry(edit.character_id) {
            write_u32(&mut output, next, edit.character_id);
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for edit in edits {
        cancelled(cancel)?;
        let offset = offsets[&edit.character_id];
        if let Some(value) = edit.bone1 {
            write_u16(&mut output, offset + 4, value);
        }
        if let Some(value) = edit.bone2 {
            write_u16(&mut output, offset + 6, value);
        }
    }
    cancelled(cancel)?;
    Ok(output)
}
