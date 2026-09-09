use super::{ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, cancelled, write_u16};
use serde::Deserialize;
use std::collections::BTreeSet;

const ENTRY_COUNT: usize = 99;
const ENTRY_BYTES: usize = 12;
const TABLE_BYTES: usize = ENTRY_COUNT * ENTRY_BYTES;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct LevelParamsEdit {
    level: usize,
    #[serde(default)]
    hp_multiplier: Option<u16>,
    #[serde(default)]
    strength: Option<u16>,
    #[serde(default)]
    defense: Option<u16>,
    #[serde(default)]
    max_strength: Option<u16>,
    #[serde(default)]
    min_strength: Option<u16>,
    #[serde(default)]
    experience: Option<u16>,
}

impl LevelParamsEdit {
    fn changes_record(&self) -> bool {
        self.hp_multiplier.is_some()
            || self.strength.is_some()
            || self.defense.is_some()
            || self.max_strength.is_some()
            || self.min_strength.is_some()
            || self.experience.is_some()
    }
}

/// Applies bounded partial edits to the fixed KH2 enemy level-parameter table.
/// Levels are zero-based record indexes. The original input is never modified.
pub fn patch_level_params_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    cancelled(cancel)?;
    if original.len() != TABLE_BYTES {
        return Err(ListPatchError::InvalidLevelParamsTable(
            "expected exactly 99 twelve-byte records",
        ));
    }
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }

    let edits: Vec<LevelParamsEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidLevelParamsPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidLevelParamsPatch(
            "at least one level-parameter edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidLevelParamsPatch(
            "too many level-parameter edits".into(),
        ));
    }

    let mut levels = BTreeSet::new();
    for edit in &edits {
        cancelled(cancel)?;
        if edit.level >= ENTRY_COUNT {
            return Err(ListPatchError::InvalidLevelParamsPatch(format!(
                "level {} is outside the fixed 0..98 table",
                edit.level
            )));
        }
        if !levels.insert(edit.level) {
            return Err(ListPatchError::InvalidLevelParamsPatch(format!(
                "duplicate level {}",
                edit.level
            )));
        }
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidLevelParamsPatch(format!(
                "level {} does not change any field",
                edit.level
            )));
        }
    }

    let mut output = original.to_vec();
    for edit in edits {
        cancelled(cancel)?;
        let offset = edit.level * ENTRY_BYTES;
        for (field_offset, value) in [
            (0, edit.hp_multiplier),
            (2, edit.strength),
            (4, edit.defense),
            (6, edit.max_strength),
            (8, edit.min_strength),
            (10, edit.experience),
        ] {
            if let Some(value) = value {
                write_u16(&mut output, offset + field_offset, value);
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
        let mut bytes = vec![0_u8; TABLE_BYTES];
        for level in 0..ENTRY_COUNT {
            for field in 0..6 {
                write_u16(
                    &mut bytes,
                    level * ENTRY_BYTES + field * 2,
                    (level * 10 + field) as u16,
                );
            }
        }
        bytes
    }

    #[test]
    fn patches_only_declared_fields() {
        let original = fixture();
        let output = patch_level_params_table(
            &original,
            b"- Level: 2\n  HpMultiplier: 150\n  Experience: 900\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(u16::from_le_bytes(output[24..26].try_into().unwrap()), 150);
        assert_eq!(u16::from_le_bytes(output[34..36].try_into().unwrap()), 900);
        assert_eq!(&output[26..34], &original[26..34]);
        assert_eq!(&output[..24], &original[..24]);
        assert_eq!(&output[36..], &original[36..]);
    }

    #[test]
    fn rejects_invalid_size_levels_duplicates_empty_edits_and_cancellation() {
        assert!(matches!(
            patch_level_params_table(
                &fixture()[..TABLE_BYTES - 1],
                b"- { Level: 0, Strength: 1 }",
                &|| false
            ),
            Err(ListPatchError::InvalidLevelParamsTable(_))
        ));
        for yaml in [
            b"- { Level: 99, Strength: 1 }".as_slice(),
            b"- { Level: 1, Strength: 1 }\n- { Level: 1, Defense: 2 }".as_slice(),
            b"- { Level: 1 }".as_slice(),
        ] {
            assert!(matches!(
                patch_level_params_table(&fixture(), yaml, &|| false),
                Err(ListPatchError::InvalidLevelParamsPatch(_))
            ));
        }
        assert_eq!(
            patch_level_params_table(&fixture(), b"- { Level: 0, Strength: 1 }", &|| true),
            Err(ListPatchError::Cancelled)
        );
    }
}
