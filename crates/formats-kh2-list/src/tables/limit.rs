//! The limits that Sora does with his friends.

use serde::de::Visitor;
use serde::{Deserialize, Deserializer};
use std::fmt;

use crate::bytes::{check_file_name, put_file_name};
use crate::error::ListPatchError;
use crate::records::{RecordEdit, fields, patch_records};

const ENTRY_BYTES: usize = 64;

const PADDING_BYTES: usize = 19;

#[derive(Debug, Clone, Copy)]
struct Actor(u8);

impl<'de> Deserialize<'de> for Actor {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ActorVisitor;

        impl Visitor<'_> for ActorVisitor {
            type Value = Actor;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a documented character name or an unsigned byte")
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                u8::try_from(value)
                    .map(Actor)
                    .map_err(|_| E::custom("actor id must be an unsigned byte"))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                u8::try_from(value)
                    .map(Actor)
                    .map_err(|_| E::custom("actor id must be an unsigned byte"))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                let normalized = value
                    .chars()
                    .filter(|character| !matches!(character, ' ' | '_' | '-' | '.'))
                    .flat_map(char::to_lowercase)
                    .collect::<String>();
                let id = match normalized.as_str() {
                    "none" => 0,
                    "sora" => 1,
                    "donald" => 2,
                    "goofy" => 3,
                    "mickey" => 4,
                    "auron" => 5,
                    "mulan" => 6,
                    "aladdin" => 7,
                    "sparrow" | "jacksparrow" => 8,
                    "beast" => 9,
                    "jack" | "jackskellington" => 10,
                    "simba" => 11,
                    "tron" => 12,
                    "riku" => 13,
                    "roxas" => 14,
                    "ping" => 15,
                    "goofywi" => 16,
                    "soralm" => 17,
                    "mickeynocoat" => 18,
                    "rikualternate" => 19,
                    "soralk" => 20,
                    "donaldwi" => 21,
                    "donaldlk" => 22,
                    "goofyweapon" => 23,
                    "goofylk" => 24,
                    "soraweaponr" => 25,
                    "mickeycoatnohood" => 26,
                    "sorakh1" => 27,
                    "stitch" => 200,
                    "genie" => 201,
                    "peterpan" => 202,
                    "tinkerbell" => 203,
                    "chickenlittle" => 204,
                    _ => return Err(E::custom(format!("unknown actor name `{value}`"))),
                };
                Ok(Actor(id))
            }
        }

        deserializer.deserialize_any(ActorVisitor)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct LimitEdit {
    id: u8,
    character: Actor,
    summon: Actor,
    group: u8,
    world: u8,
    file_name: Option<String>,
    spawn_id: Option<u32>,
    command: Option<u16>,
    limit: Option<u16>,
    padding: Option<Vec<u8>>,
}

fields!(LimitEdit {
    spawn_id: 36,
    command: 40,
    limit: 42,
});

impl LimitEdit {
    /// An empty padding is the same as none.
    fn padding(&self) -> Option<&[u8]> {
        self.padding
            .as_deref()
            .filter(|padding| !padding.is_empty())
    }
}

impl RecordEdit for LimitEdit {
    type Key = (u8, u8, u8, u8, u8);

    const NAME: &'static str = "limit";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const FILE_TYPE: u32 = 2;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidLimitTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidLimitPatch;

    fn key(&self) -> Self::Key {
        (
            self.id,
            self.character.0,
            self.summon.0,
            self.group,
            self.world,
        )
    }

    fn read_key(record: &[u8]) -> Self::Key {
        (record[0], record[1], record[2], record[3], record[44])
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        (record[0], record[1], record[2], record[3], record[44]) = key;
    }

    fn check(&self) -> Result<(), String> {
        self.file_name.as_deref().map_or(Ok(()), check_file_name)?;
        if self
            .padding()
            .is_some_and(|padding| padding.len() != PADDING_BYTES)
        {
            return Err(format!(
                "Padding must be empty or have {PADDING_BYTES} bytes"
            ));
        }
        Ok(())
    }

    fn changes_record(&self) -> bool {
        self.declares_any() || self.file_name.is_some() || self.padding().is_some()
    }

    fn is_complete(&self) -> bool {
        self.declares_all() && self.file_name.is_some()
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        put_file_name(record, 4, self.file_name.as_deref());
        if let Some(padding) = self.padding() {
            record[45..].copy_from_slice(padding);
        }
        Ok(())
    }
}

/// Changes the limits. Records are chosen by `Id`, `Character`, `Summon`, `Group` and
/// `World`.
pub fn patch_limit_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<LimitEdit>(original, patch_yaml, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::{write_u16, write_u32};
    use crate::limits::{MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES};
    use crate::records::HEADER_BYTES;

    fn record(key: (u8, u8, u8, u8, u8), file_name: &str, marker: u8) -> [u8; ENTRY_BYTES] {
        let mut record = [0_u8; ENTRY_BYTES];
        record[0] = key.0;
        record[1] = key.1;
        record[2] = key.2;
        record[3] = key.3;
        put_file_name(&mut record, 4, Some(file_name));
        write_u32(&mut record, 36, 100);
        write_u16(&mut record, 40, 200);
        write_u16(&mut record, 42, 300);
        record[44] = key.4;
        record[45..].fill(marker);
        record
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES];
        write_u32(&mut bytes, 0, 2);
        write_u32(&mut bytes, 4, 2);
        bytes.extend_from_slice(&record((1, 1, 0, 0, 0), "limit/SORA.lm", 0xaa));
        bytes.extend_from_slice(&record((1, 1, 0, 0, 10), "limit/SORA_W10.lm", 0xbb));
        bytes
    }

    const COMPLETE: &str = "FileName: limit/NEW.lm, SpawnId: 10, Command: 20, Limit: 30";

    #[test]
    fn patches_complete_key_and_preserves_omitted_fields() {
        let original = fixture();
        let output = patch_limit_table(
            &original,
            b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 10, Command: 999, Padding: [] }",
            &|| false,
        )
        .unwrap();
        assert_eq!(
            &output[..HEADER_BYTES + ENTRY_BYTES],
            &original[..HEADER_BYTES + ENTRY_BYTES]
        );
        let offset = HEADER_BYTES + ENTRY_BYTES;
        assert_eq!(
            u16::from_le_bytes(output[offset + 40..offset + 42].try_into().unwrap()),
            999
        );
        assert_eq!(&output[offset + 45..offset + ENTRY_BYTES], &[0xbb; 19]);
    }

    #[test]
    fn accepts_documented_names_and_numeric_actor_ids() {
        let yaml = format!(
            "- {{ Id: 3, Character: Jack Sparrow, Summon: 204, Group: 2, World: 4, {COMPLETE} }}\n- {{ Id: 2, Character: PeterPan, Summon: Tinker Bell, Group: 1, World: 3, {COMPLETE} }}\n"
        );
        let output = patch_limit_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        let first = HEADER_BYTES + ENTRY_BYTES * 2;
        let second = first + ENTRY_BYTES;
        assert_eq!(&output[first..first + 4], &[2, 202, 203, 1]);
        assert_eq!(output[first + 44], 3);
        assert_eq!(&output[second..second + 4], &[3, 8, 204, 2]);
        assert_eq!(output[second + 44], 4);
        assert_eq!(&output[first + 45..first + ENTRY_BYTES], &[0; 19]);
    }

    #[test]
    fn applies_explicit_padding_to_complete_new_record() {
        let padding = (1..=19)
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let yaml = format!(
            "- {{ Id: 4, Character: Donald, Summon: Goofy, Group: 0, World: 0, {COMPLETE}, Padding: [{padding}] }}"
        );
        let output = patch_limit_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        let offset = HEADER_BYTES + ENTRY_BYTES * 2;
        assert_eq!(
            &output[offset + 45..offset + ENTRY_BYTES],
            &(1_u8..=19).collect::<Vec<_>>()
        );
    }

    #[test]
    fn rejects_invalid_tables() {
        let mut wrong_type = fixture();
        wrong_type[0] = 1;
        let mut duplicate = fixture();
        duplicate[HEADER_BYTES + ENTRY_BYTES + 44] = 0;
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [wrong_type, duplicate, fixture()[..135].to_vec(), trailing] {
            assert!(matches!(
                patch_limit_table(
                    &invalid,
                    b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 2 }",
                    &|| false
                ),
                Err(ListPatchError::InvalidLimitTable(_))
            ));
        }
    }

    #[test]
    fn rejects_invalid_patches_limits_and_cancellation() {
        let invalid = [
            "[]".to_owned(),
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0 }".to_owned(),
            "- { Id: 9, Character: Sora, Summon: None, Group: 0, World: 0, Command: 2 }".to_owned(),
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 2 }\n- { Id: 1, Character: 1, Summon: 0, Group: 0, World: 0, Limit: 3 }".to_owned(),
            "- { Id: 1, Character: Unknown, Summon: None, Group: 0, World: 0, Command: 2 }".to_owned(),
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Extra: 2 }".to_owned(),
            "- { Id: 1, Character: 256, Summon: 0, Group: 0, World: 0, Command: 2 }".to_owned(),
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, FileName: '' }".to_owned(),
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, FileName: '12345678901234567890123456789012' }".to_owned(),
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, FileName: 'limit/é.lm' }".to_owned(),
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Padding: [1] }".to_owned(),
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Padding: [] }".to_owned(),
        ];
        for yaml in invalid {
            assert!(matches!(
                patch_limit_table(&fixture(), yaml.as_bytes(), &|| false),
                Err(ListPatchError::InvalidLimitPatch(_))
            ));
        }
        assert_eq!(
            patch_limit_table(
                &fixture(),
                b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 2 }",
                &|| true
            ),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_limit_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_limit_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        let too_many =
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 2 }\n"
                .repeat(MAX_PATCH_ENTRIES + 1);
        assert!(matches!(
            patch_limit_table(&fixture(), too_many.as_bytes(), &|| false),
            Err(ListPatchError::InvalidLimitPatch(_))
        ));
    }
}
