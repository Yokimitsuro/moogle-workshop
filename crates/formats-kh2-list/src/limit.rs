use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::de::Visitor;
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, btree_map::Entry};
use std::fmt;

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 64;
const FILE_NAME_BYTES: usize = 32;
const PADDING_BYTES: usize = 19;

type LimitKey = (u8, u8, u8, u8, u8);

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
    #[serde(default)]
    file_name: Option<String>,
    #[serde(default)]
    spawn_id: Option<u32>,
    #[serde(default)]
    command: Option<u16>,
    #[serde(default)]
    limit: Option<u16>,
    #[serde(default)]
    padding: Option<Vec<u8>>,
}

impl LimitEdit {
    const fn key(&self) -> LimitKey {
        (
            self.id,
            self.character.0,
            self.summon.0,
            self.group,
            self.world,
        )
    }

    fn changes_record(&self) -> bool {
        self.file_name.is_some()
            || self.spawn_id.is_some()
            || self.command.is_some()
            || self.limit.is_some()
            || self
                .padding
                .as_ref()
                .is_some_and(|padding| !padding.is_empty())
    }

    fn is_complete(&self) -> bool {
        self.file_name.is_some()
            && self.spawn_id.is_some()
            && self.command.is_some()
            && self.limit.is_some()
    }

    fn validate(&self) -> Result<(), ListPatchError> {
        if let Some(file_name) = &self.file_name {
            validate_file_name(file_name)?;
        }
        if self
            .padding
            .as_ref()
            .is_some_and(|padding| !padding.is_empty() && padding.len() != PADDING_BYTES)
        {
            return Err(ListPatchError::InvalidLimitPatch(format!(
                "limit {:?} Padding must be empty or contain exactly {PADDING_BYTES} bytes",
                self.key()
            )));
        }
        Ok(())
    }
}

fn validate_file_name(value: &str) -> Result<(), ListPatchError> {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() >= FILE_NAME_BYTES {
        return Err(ListPatchError::InvalidLimitPatch(
            "FileName must contain between 1 and 31 bytes".into(),
        ));
    }
    if !bytes.iter().all(|byte| (0x20..=0x7e).contains(byte)) {
        return Err(ListPatchError::InvalidLimitPatch(
            "FileName must contain printable ASCII only".into(),
        ));
    }
    Ok(())
}

fn write_file_name(output: &mut [u8], offset: usize, value: &str) {
    output[offset..offset + FILE_NAME_BYTES].fill(0);
    output[offset..offset + value.len()].copy_from_slice(value.as_bytes());
}

/// Applies bounded partial edits to the documented KH2 limit table.
///
/// Records are selected by the complete `(Id, Character, Summon, Group, World)`
/// key. Existing records retain their order and omitted fields. Complete new
/// records are appended in ascending key order with zero padding by default.
pub fn patch_limit_table(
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
        return Err(ListPatchError::InvalidLimitTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 2 {
        return Err(ListPatchError::InvalidLimitTable("unexpected file type"));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidLimitTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidLimitTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<LimitEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidLimitPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidLimitPatch(
            "at least one limit edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidLimitPatch(
            "too many limit edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let key = (
            original[offset],
            original[offset + 1],
            original[offset + 2],
            original[offset + 3],
            original[offset + 44],
        );
        if offsets.insert(key, offset).is_some() {
            return Err(ListPatchError::InvalidLimitTable(
                "duplicate Id, Character, Summon, Group, and World key",
            ));
        }
    }

    let mut patches = BTreeMap::new();
    for edit in edits {
        cancelled(cancel)?;
        edit.validate()?;
        let key = edit.key();
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidLimitPatch(format!(
                "limit {key:?} does not change any field"
            )));
        }
        if !offsets.contains_key(&key) && !edit.is_complete() {
            return Err(ListPatchError::InvalidLimitPatch(format!(
                "new limit {key:?} must declare every data field"
            )));
        }
        if patches.insert(key, edit).is_some() {
            return Err(ListPatchError::InvalidLimitPatch(format!(
                "duplicate limit key {key:?}"
            )));
        }
    }

    let added = patches
        .keys()
        .filter(|key| !offsets.contains_key(key))
        .count();
    let output_count = count
        .checked_add(added)
        .ok_or(ListPatchError::InvalidLimitTable("count overflow"))?;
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
            output[next] = key.0;
            output[next + 1] = key.1;
            output[next + 2] = key.2;
            output[next + 3] = key.3;
            output[next + 44] = key.4;
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for (key, edit) in patches {
        cancelled(cancel)?;
        let offset = offsets[&key];
        if let Some(value) = edit.file_name {
            write_file_name(&mut output, offset + 4, &value);
        }
        if let Some(value) = edit.spawn_id {
            write_u32(&mut output, offset + 36, value);
        }
        if let Some(value) = edit.command {
            write_u16(&mut output, offset + 40, value);
        }
        if let Some(value) = edit.limit {
            write_u16(&mut output, offset + 42, value);
        }
        if let Some(padding) = edit.padding.filter(|padding| !padding.is_empty()) {
            output[offset + 45..offset + ENTRY_BYTES].copy_from_slice(&padding);
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(key: LimitKey, file_name: &str, marker: u8) -> [u8; ENTRY_BYTES] {
        let mut record = [0_u8; ENTRY_BYTES];
        record[0] = key.0;
        record[1] = key.1;
        record[2] = key.2;
        record[3] = key.3;
        write_file_name(&mut record, 4, file_name);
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
