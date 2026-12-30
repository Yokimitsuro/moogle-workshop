//! Health and weaknesses of the enemies.

use serde::Deserialize;

use crate::bytes::{read_u16, write_u16};
use crate::error::ListPatchError;
use crate::records::{RecordEdit, fields, patch_records};

const ENTRY_BYTES: usize = 92;

const HEALTH_SLOTS: usize = 32;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct EnemyEdit {
    id: u16,
    level: Option<u16>,
    health: Option<Vec<u16>>,
    max_damage: Option<u16>,
    min_damage: Option<u16>,
    physical_weakness: Option<u16>,
    fire_weakness: Option<u16>,
    ice_weakness: Option<u16>,
    thunder_weakness: Option<u16>,
    dark_weakness: Option<u16>,
    light_weakness: Option<u16>,
    general_weakness: Option<u16>,
    experience: Option<u16>,
    prize: Option<u16>,
    bonus_level: Option<u16>,
}

fields!(EnemyEdit {
    level: 2,
    max_damage: 68,
    min_damage: 70,
    physical_weakness: 72,
    fire_weakness: 74,
    ice_weakness: 76,
    thunder_weakness: 78,
    dark_weakness: 80,
    light_weakness: 82,
    general_weakness: 84,
    experience: 86,
    prize: 88,
    bonus_level: 90,
});

impl RecordEdit for EnemyEdit {
    type Key = u16;

    const NAME: &'static str = "enemy";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const FILE_TYPE: u32 = 2;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidEnemyTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidEnemyPatch;

    fn key(&self) -> Self::Key {
        self.id
    }

    fn read_key(record: &[u8]) -> Self::Key {
        read_u16(record, 0)
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        write_u16(record, 0, key);
    }

    fn check(&self) -> Result<(), String> {
        if self.level.is_some_and(|level| level > 99) {
            return Err("Level must be between 0 and 99".into());
        }
        let slots = self.health.as_ref().map(Vec::len);
        if slots.is_some_and(|slots| !(1..=HEALTH_SLOTS).contains(&slots)) {
            return Err(format!(
                "Health must have between 1 and {HEALTH_SLOTS} values"
            ));
        }
        Ok(())
    }

    fn changes_record(&self) -> bool {
        self.declares_any() || self.health.is_some()
    }

    fn is_complete(&self) -> bool {
        let slots = self.health.as_ref().map(Vec::len);
        self.declares_all() && slots == Some(HEALTH_SLOTS)
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        for (index, value) in self.health.iter().flatten().enumerate() {
            write_u16(record, 4 + index * 2, *value);
        }
        Ok(())
    }
}

/// Changes the enemies. Records are chosen by `Id`. `Health` changes only its first
/// values, but a new enemy must declare the 32.
pub fn patch_enemy_params_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<EnemyEdit>(original, patch_yaml, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::write_u32;
    use crate::limits::{MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES};
    use crate::records::HEADER_BYTES;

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
