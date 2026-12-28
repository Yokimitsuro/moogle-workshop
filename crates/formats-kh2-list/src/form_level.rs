//! What each form gets when it goes up a level.

use serde::Deserialize;
use std::collections::BTreeMap;

use crate::error::ListPatchError;
use crate::patch::{check_sizes, read_yaml};
use crate::records::{RecordEdit, apply_edits, fields};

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
    growth_ability_level: Option<u8>,
    anti_rate: Option<u8>,
    ability: Option<u16>,
    experience: Option<i32>,
}

fields!(FormLevelEdit {
    ability: 2,
    experience: 4
});

/// A level and the form that it is written under.
struct FormEdit(FormName, FormLevelEdit);

impl RecordEdit for FormEdit {
    type Key = (u8, u8);

    const NAME: &'static str = "form-level";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const FILE_TYPE: u32 = 2;
    const KEEPS_ORDER: bool = true;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidFormLevelTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidFormLevelPatch;

    fn key(&self) -> Self::Key {
        (self.1.form_id, self.1.form_level)
    }

    fn read_key(record: &[u8]) -> Self::Key {
        (record[0] & 0x0f, record[0] >> 4)
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        record[0] = key.0 | (key.1 << 4);
    }

    fn check(&self) -> Result<(), String> {
        let Self(form, edit) = self;
        if edit.form_id != form.id() {
            return Err(format!("{form:?} requires FormId {}", form.id()));
        }
        // These values share a byte with another one.
        let small = [
            Some(edit.form_level),
            edit.growth_ability_level,
            edit.anti_rate,
        ];
        if small.into_iter().flatten().any(|value| value > 0x0f) {
            return Err("FormLevel, GrowthAbilityLevel and AntiRate must fit in four bits".into());
        }
        Ok(())
    }

    fn changes_record(&self) -> bool {
        let Self(_, edit) = self;
        edit.declares_any() || edit.growth_ability_level.is_some() || edit.anti_rate.is_some()
    }

    fn is_complete(&self) -> bool {
        let Self(_, edit) = self;
        edit.declares_all() && edit.growth_ability_level.is_some() && edit.anti_rate.is_some()
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        let Self(_, edit) = self;
        edit.write_fields(record);
        if let Some(value) = edit.anti_rate {
            record[1] = (record[1] & 0xf0) | value;
        }
        if let Some(value) = edit.growth_ability_level {
            record[1] = (record[1] & 0x0f) | (value << 4);
        }
        Ok(())
    }
}

/// Changes the levels. The patch has a list of levels for each form.
pub fn patch_form_level_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    check_sizes(original, patch_yaml, cancel)?;
    let forms: BTreeMap<FormName, Vec<FormLevelEdit>> =
        read_yaml(patch_yaml, ListPatchError::InvalidFormLevelPatch)?;
    let edits = forms
        .into_iter()
        .flat_map(|(form, edits)| edits.into_iter().map(move |edit| FormEdit(form, edit)))
        .collect();
    apply_edits::<FormEdit>(original, edits, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::{write_u16, write_u32};
    use crate::records::HEADER_BYTES;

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
