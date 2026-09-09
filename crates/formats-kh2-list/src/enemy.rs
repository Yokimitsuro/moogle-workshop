use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 92;
const HEALTH_SLOTS: usize = 32;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct EnemyEdit {
    id: u16,
    #[serde(default)]
    level: Option<u16>,
    #[serde(default)]
    health: Option<Vec<u16>>,
    #[serde(default)]
    max_damage: Option<u16>,
    #[serde(default)]
    min_damage: Option<u16>,
    #[serde(default)]
    physical_weakness: Option<u16>,
    #[serde(default)]
    fire_weakness: Option<u16>,
    #[serde(default)]
    ice_weakness: Option<u16>,
    #[serde(default)]
    thunder_weakness: Option<u16>,
    #[serde(default)]
    dark_weakness: Option<u16>,
    #[serde(default)]
    light_weakness: Option<u16>,
    #[serde(default)]
    general_weakness: Option<u16>,
    #[serde(default)]
    experience: Option<u16>,
    #[serde(default)]
    prize: Option<u16>,
    #[serde(default)]
    bonus_level: Option<u16>,
}

impl EnemyEdit {
    fn changes_record(&self) -> bool {
        self.level.is_some()
            || self.health.is_some()
            || self.max_damage.is_some()
            || self.min_damage.is_some()
            || self.physical_weakness.is_some()
            || self.fire_weakness.is_some()
            || self.ice_weakness.is_some()
            || self.thunder_weakness.is_some()
            || self.dark_weakness.is_some()
            || self.light_weakness.is_some()
            || self.general_weakness.is_some()
            || self.experience.is_some()
            || self.prize.is_some()
            || self.bonus_level.is_some()
    }

    fn is_complete(&self) -> bool {
        self.level.is_some()
            && self
                .health
                .as_ref()
                .is_some_and(|health| health.len() == HEALTH_SLOTS)
            && self.max_damage.is_some()
            && self.min_damage.is_some()
            && self.physical_weakness.is_some()
            && self.fire_weakness.is_some()
            && self.ice_weakness.is_some()
            && self.thunder_weakness.is_some()
            && self.dark_weakness.is_some()
            && self.light_weakness.is_some()
            && self.general_weakness.is_some()
            && self.experience.is_some()
            && self.prize.is_some()
            && self.bonus_level.is_some()
    }
}

/// Applies bounded partial edits to the documented KH2 enemy-parameter table.
///
/// Existing records are selected by `Id`, retain their original order, and
/// preserve omitted fields. A declared `Health` list updates its leading slots
/// and may contain between one and 32 values. Complete new records append in
/// ascending ID order and must declare all 32 health slots.
pub fn patch_enemy_params_table(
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
        return Err(ListPatchError::InvalidEnemyTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 2 {
        return Err(ListPatchError::InvalidEnemyTable("unexpected file type"));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidEnemyTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidEnemyTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<EnemyEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidEnemyPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidEnemyPatch(
            "at least one enemy edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidEnemyPatch(
            "too many enemy edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let id = u16::from_le_bytes(original[offset..offset + 2].try_into().expect("record"));
        if offsets.insert(id, offset).is_some() {
            return Err(ListPatchError::InvalidEnemyTable("duplicate enemy id"));
        }
    }

    let mut patches = BTreeMap::new();
    for edit in edits {
        cancelled(cancel)?;
        if edit.level.is_some_and(|level| level > 99) {
            return Err(ListPatchError::InvalidEnemyPatch(format!(
                "enemy {} has a level outside 0 through 99",
                edit.id
            )));
        }
        if let Some(health) = &edit.health
            && (health.is_empty() || health.len() > HEALTH_SLOTS)
        {
            return Err(ListPatchError::InvalidEnemyPatch(format!(
                "enemy {} must declare between one and 32 health values",
                edit.id
            )));
        }
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidEnemyPatch(format!(
                "enemy {} does not change any field",
                edit.id
            )));
        }
        if !offsets.contains_key(&edit.id) && !edit.is_complete() {
            return Err(ListPatchError::InvalidEnemyPatch(format!(
                "new enemy {} must declare every field and exactly 32 health values",
                edit.id
            )));
        }
        let id = edit.id;
        if patches.insert(id, edit).is_some() {
            return Err(ListPatchError::InvalidEnemyPatch(format!(
                "duplicate enemy id {id}"
            )));
        }
    }

    let additions = patches
        .keys()
        .filter(|id| !offsets.contains_key(id))
        .count();
    let output_count = count
        .checked_add(additions)
        .ok_or(ListPatchError::InvalidEnemyTable("count overflow"))?;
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
    for id in patches.keys() {
        if let Entry::Vacant(entry) = offsets.entry(*id) {
            write_u16(&mut output, next, *id);
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for (id, edit) in patches {
        cancelled(cancel)?;
        let offset = offsets[&id];
        if let Some(level) = edit.level {
            write_u16(&mut output, offset + 2, level);
        }
        if let Some(health) = edit.health {
            for (index, value) in health.into_iter().enumerate() {
                write_u16(&mut output, offset + 4 + index * 2, value);
            }
        }
        for (field_offset, value) in [
            (68, edit.max_damage),
            (70, edit.min_damage),
            (72, edit.physical_weakness),
            (74, edit.fire_weakness),
            (76, edit.ice_weakness),
            (78, edit.thunder_weakness),
            (80, edit.dark_weakness),
            (82, edit.light_weakness),
            (84, edit.general_weakness),
            (86, edit.experience),
            (88, edit.prize),
            (90, edit.bonus_level),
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

    fn record(id: u16, level: u16, seed: u16) -> [u8; ENTRY_BYTES] {
        let mut record = [0_u8; ENTRY_BYTES];
        write_u16(&mut record, 0, id);
        write_u16(&mut record, 2, level);
        for index in 0..HEALTH_SLOTS {
            write_u16(&mut record, 4 + index * 2, seed + index as u16);
        }
        for (index, offset) in (68..ENTRY_BYTES).step_by(2).enumerate() {
            write_u16(&mut record, offset, seed + 100 + index as u16);
        }
        record
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES];
        write_u32(&mut bytes, 0, 2);
        write_u32(&mut bytes, 4, 2);
        bytes.extend_from_slice(&record(1, 10, 100));
        bytes.extend_from_slice(&record(2, 20, 200));
        bytes
    }

    #[test]
    fn patches_existing_record_and_preserves_omitted_values() {
        let original = fixture();
        let output = patch_enemy_params_table(
            &original,
            b"- Id: 2\n  Level: 0\n  Health: [900, 901]\n  FireWeakness: 250\n",
            &|| false,
        )
        .unwrap();
        let offset = HEADER_BYTES + ENTRY_BYTES;
        assert_eq!(
            u16::from_le_bytes(output[offset + 2..offset + 4].try_into().unwrap()),
            0
        );
        assert_eq!(
            u16::from_le_bytes(output[offset + 4..offset + 6].try_into().unwrap()),
            900
        );
        assert_eq!(
            u16::from_le_bytes(output[offset + 6..offset + 8].try_into().unwrap()),
            901
        );
        assert_eq!(
            &output[offset + 8..offset + 68],
            &original[offset + 8..offset + 68]
        );
        assert_eq!(
            u16::from_le_bytes(output[offset + 74..offset + 76].try_into().unwrap()),
            250
        );
        assert_eq!(
            &output[..HEADER_BYTES + ENTRY_BYTES],
            &original[..HEADER_BYTES + ENTRY_BYTES]
        );
    }

    #[test]
    fn appends_complete_records_in_id_order() {
        let health = (1..=HEALTH_SLOTS)
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let complete = |id: u16, level: u16| {
            format!(
                "- Id: {id}\n  Level: {level}\n  Health: [{health}]\n  MaxDamage: 1\n  MinDamage: 2\n  PhysicalWeakness: 3\n  FireWeakness: 4\n  IceWeakness: 5\n  ThunderWeakness: 6\n  DarkWeakness: 7\n  LightWeakness: 8\n  GeneralWeakness: 9\n  Experience: 10\n  Prize: 11\n  BonusLevel: 12\n"
            )
        };
        let yaml = format!("{}{}", complete(9, 90), complete(3, 30));
        let output = patch_enemy_params_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        let first = HEADER_BYTES + ENTRY_BYTES * 2;
        let second = first + ENTRY_BYTES;
        assert_eq!(
            u16::from_le_bytes(output[first..first + 2].try_into().unwrap()),
            3
        );
        assert_eq!(
            u16::from_le_bytes(output[second..second + 2].try_into().unwrap()),
            9
        );
    }

    #[test]
    fn rejects_invalid_tables() {
        let mut wrong_type = fixture();
        wrong_type[0] = 1;
        let mut duplicate = fixture();
        write_u16(&mut duplicate, HEADER_BYTES + ENTRY_BYTES, 1);
        let mut trailing = fixture();
        trailing.push(0);
        let mut overflowing_count = fixture();
        write_u32(&mut overflowing_count, 4, u32::MAX);
        for invalid in [wrong_type, duplicate, trailing, overflowing_count] {
            assert!(matches!(
                patch_enemy_params_table(&invalid, b"- { Id: 1, Level: 2 }", &|| false),
                Err(ListPatchError::InvalidEnemyTable(_))
            ));
        }
        let complete = fixture();
        for length in 0..complete.len() {
            assert!(matches!(
                patch_enemy_params_table(&complete[..length], b"- { Id: 1, Level: 2 }", &|| false),
                Err(ListPatchError::InvalidEnemyTable(_))
            ));
        }
    }

    #[test]
    fn rejects_invalid_patches_limits_and_cancellation() {
        let invalid = [
            "[]",
            "- { Id: 1 }",
            "- { Id: 1, Level: 100 }",
            "- { Id: 1, Health: [] }",
            "- { Id: 1, Health: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33] }",
            "- { Id: 3, Level: 1, Health: [1] }",
            "- { Id: 1, Level: 2 }\n- { Id: 1, Prize: 3 }",
            "- { Id: 1, Unknown: 2 }",
            "- { Id: 65536, Level: 2 }",
        ];
        for yaml in invalid {
            assert!(
                matches!(
                    patch_enemy_params_table(&fixture(), yaml.as_bytes(), &|| false),
                    Err(ListPatchError::InvalidEnemyPatch(_))
                ),
                "{yaml}"
            );
        }
        assert_eq!(
            patch_enemy_params_table(&fixture(), b"- { Id: 1, Level: 2 }", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_enemy_params_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_enemy_params_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        let too_many = "- { Id: 1, Level: 2 }\n".repeat(MAX_PATCH_ENTRIES + 1);
        assert!(matches!(
            patch_enemy_params_table(&fixture(), too_many.as_bytes(), &|| false),
            Err(ListPatchError::InvalidEnemyPatch(_))
        ));
    }
}
