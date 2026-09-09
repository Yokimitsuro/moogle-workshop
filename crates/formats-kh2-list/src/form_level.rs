use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 8;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
enum FormName {
    Summon,
    Valor,
    Wisdom,
    Limit,
    Master,
    Final,
    Anti,
}

impl FormName {
    fn id(self) -> u8 {
        match self {
            Self::Summon => 0,
            Self::Valor => 1,
            Self::Wisdom => 2,
            Self::Limit => 3,
            Self::Master => 4,
            Self::Final => 5,
            Self::Anti => 6,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct FormLevelEdit {
    form_id: u8,
    form_level: u8,
    #[serde(default)]
    growth_ability_level: Option<u8>,
    #[serde(default)]
    anti_rate: Option<u8>,
    #[serde(default)]
    ability: Option<u16>,
    #[serde(default)]
    experience: Option<i32>,
}

impl FormLevelEdit {
    fn changes_record(&self) -> bool {
        self.growth_ability_level.is_some()
            || self.anti_rate.is_some()
            || self.ability.is_some()
            || self.experience.is_some()
    }

    fn validate(&self, group: FormName) -> Result<(), ListPatchError> {
        if self.form_id != group.id() {
            return Err(ListPatchError::InvalidFormLevelPatch(format!(
                "form group {group:?} requires FormId {}, not {}",
                group.id(),
                self.form_id
            )));
        }
        if self.form_id > 0x0f || self.form_level > 0x0f {
            return Err(ListPatchError::InvalidFormLevelPatch(
                "FormId and FormLevel must fit in four bits".into(),
            ));
        }
        if self.growth_ability_level.is_some_and(|value| value > 0x0f)
            || self.anti_rate.is_some_and(|value| value > 0x0f)
        {
            return Err(ListPatchError::InvalidFormLevelPatch(
                "GrowthAbilityLevel and AntiRate must fit in four bits".into(),
            ));
        }
        if !self.changes_record() {
            return Err(ListPatchError::InvalidFormLevelPatch(format!(
                "form {} level {} does not change any field",
                self.form_id, self.form_level
            )));
        }
        Ok(())
    }
}

/// Applies bounded partial edits to the documented KH2 form-level table.
/// Existing records retain their order and undeclared nibbles or fields. New
/// identities are appended in deterministic form/list order and must declare every
/// writable field. The original input is never modified.
pub fn patch_form_level_table(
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
        return Err(ListPatchError::InvalidFormLevelTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 2 {
        return Err(ListPatchError::InvalidFormLevelTable(
            "unexpected file type",
        ));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidFormLevelTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidFormLevelTable(
            "entry count or trailing data",
        ));
    }

    let groups: BTreeMap<FormName, Vec<FormLevelEdit>> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidFormLevelPatch(error.to_string()))?;
    let edit_count = groups.values().try_fold(0_usize, |total, edits| {
        total.checked_add(edits.len()).ok_or_else(|| {
            ListPatchError::InvalidFormLevelPatch("too many form-level edits".into())
        })
    })?;
    if edit_count == 0 {
        return Err(ListPatchError::InvalidFormLevelPatch(
            "at least one form-level edit is required".into(),
        ));
    }
    if edit_count > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidFormLevelPatch(
            "too many form-level edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let packed = original[offset];
        let identity = (packed & 0x0f, packed >> 4);
        if offsets.insert(identity, offset).is_some() {
            return Err(ListPatchError::InvalidFormLevelTable(
                "duplicate FormId/FormLevel identity",
            ));
        }
    }

    let mut identities = BTreeSet::new();
    let mut edits = Vec::with_capacity(edit_count);
    for (group, entries) in groups {
        for edit in entries {
            cancelled(cancel)?;
            edit.validate(group)?;
            let identity = (edit.form_id, edit.form_level);
            if !identities.insert(identity) {
                return Err(ListPatchError::InvalidFormLevelPatch(format!(
                    "duplicate form {} level {}",
                    edit.form_id, edit.form_level
                )));
            }
            if !offsets.contains_key(&identity)
                && (edit.growth_ability_level.is_none()
                    || edit.anti_rate.is_none()
                    || edit.ability.is_none()
                    || edit.experience.is_none())
            {
                return Err(ListPatchError::InvalidFormLevelPatch(format!(
                    "new form {} level {} must declare GrowthAbilityLevel, AntiRate, Ability and Experience",
                    edit.form_id, edit.form_level
                )));
            }
            edits.push(edit);
        }
    }

    let added = edits
        .iter()
        .filter(|edit| !offsets.contains_key(&(edit.form_id, edit.form_level)))
        .count();
    let output_count = count
        .checked_add(added)
        .ok_or(ListPatchError::InvalidFormLevelTable("count overflow"))?;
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
    for edit in &edits {
        let identity = (edit.form_id, edit.form_level);
        if let Entry::Vacant(entry) = offsets.entry(identity) {
            output[next] = edit.form_id | (edit.form_level << 4);
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for edit in edits {
        cancelled(cancel)?;
        let offset = offsets[&(edit.form_id, edit.form_level)];
        if let Some(value) = edit.anti_rate {
            output[offset + 1] = (output[offset + 1] & 0xf0) | value;
        }
        if let Some(value) = edit.growth_ability_level {
            output[offset + 1] = (output[offset + 1] & 0x0f) | (value << 4);
        }
        if let Some(value) = edit.ability {
            write_u16(&mut output, offset + 2, value);
        }
        if let Some(value) = edit.experience {
            output[offset + 4..offset + 8].copy_from_slice(&value.to_le_bytes());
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
        bytes[8] = 0x11;
        bytes[9] = 0xa3;
        write_u16(&mut bytes, 10, 100);
        bytes[12..16].copy_from_slice(&200_i32.to_le_bytes());
        bytes[16] = 0x25;
        bytes[17] = 0x40;
        write_u16(&mut bytes, 18, 300);
        bytes[20..24].copy_from_slice(&400_i32.to_le_bytes());
        bytes
    }

    #[test]
    fn patches_existing_records_and_preserves_undeclared_nibbles() {
        let output = patch_form_level_table(
            &fixture(),
            b"Valor:\n- FormId: 1\n  FormLevel: 1\n  Ability: 578\n  Experience: 12\n  GrowthAbilityLevel: 7\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(output.len(), fixture().len());
        assert_eq!(output[9], 0x73);
        assert_eq!(u16::from_le_bytes(output[10..12].try_into().unwrap()), 578);
        assert_eq!(i32::from_le_bytes(output[12..16].try_into().unwrap()), 12);
        assert_eq!(&output[16..], &fixture()[16..]);
    }

    #[test]
    fn appends_complete_new_records_in_deterministic_order() {
        let output = patch_form_level_table(
            &fixture(),
            b"Final:\n- FormId: 5\n  FormLevel: 3\n  GrowthAbilityLevel: 2\n  AntiRate: 4\n  Ability: 600\n  Experience: 700\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 3);
        assert_eq!(&output[24..32], &[0x35, 0x24, 0x58, 0x02, 0xbc, 0x02, 0, 0]);
    }

    #[test]
    fn rejects_group_mismatches_and_incomplete_new_records() {
        assert!(matches!(
            patch_form_level_table(
                &fixture(),
                b"Final: [{ FormId: 4, FormLevel: 2, Ability: 1 }]",
                &|| false
            ),
            Err(ListPatchError::InvalidFormLevelPatch(message))
                if message.contains("requires FormId")
        ));
        assert!(matches!(
            patch_form_level_table(
                &fixture(),
                b"Final: [{ FormId: 5, FormLevel: 3, Ability: 1 }]",
                &|| false
            ),
            Err(ListPatchError::InvalidFormLevelPatch(message))
                if message.contains("must declare")
        ));
    }

    #[test]
    fn rejects_invalid_tables_and_cancellation_without_output() {
        let mut invalid = fixture();
        invalid[0] = 1;
        assert_eq!(
            patch_form_level_table(
                &invalid,
                b"Valor: [{ FormId: 1, FormLevel: 1, Ability: 1 }]",
                &|| false
            ),
            Err(ListPatchError::InvalidFormLevelTable(
                "unexpected file type"
            ))
        );
        assert_eq!(
            patch_form_level_table(
                &fixture(),
                b"Valor: [{ FormId: 1, FormLevel: 1, Ability: 1 }]",
                &|| true
            ),
            Err(ListPatchError::Cancelled)
        );
    }
}
