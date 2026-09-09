use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 56;
const FILE_NAME_BYTES: usize = 32;

type MagicKey = (u8, u8, u8);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct MagicEdit {
    id: u8,
    level: u8,
    world: u8,
    #[serde(default)]
    file_name: Option<String>,
    #[serde(default)]
    item: Option<u16>,
    #[serde(default)]
    command: Option<u16>,
    #[serde(default)]
    ground_motion: Option<i16>,
    #[serde(default)]
    ground_blend: Option<i16>,
    #[serde(default)]
    finish_motion: Option<i16>,
    #[serde(default)]
    finish_blend: Option<i16>,
    #[serde(default)]
    air_motion: Option<i16>,
    #[serde(default)]
    air_blend: Option<i16>,
    #[serde(default)]
    voice: Option<i16>,
    #[serde(default)]
    voice_finisher: Option<i16>,
    #[serde(default)]
    voice_self: Option<i16>,
}

impl MagicEdit {
    const fn key(&self) -> MagicKey {
        (self.id, self.level, self.world)
    }

    fn changes_record(&self) -> bool {
        self.file_name.is_some()
            || self.item.is_some()
            || self.command.is_some()
            || self.ground_motion.is_some()
            || self.ground_blend.is_some()
            || self.finish_motion.is_some()
            || self.finish_blend.is_some()
            || self.air_motion.is_some()
            || self.air_blend.is_some()
            || self.voice.is_some()
            || self.voice_finisher.is_some()
            || self.voice_self.is_some()
    }

    fn is_complete(&self) -> bool {
        self.file_name.is_some()
            && self.item.is_some()
            && self.command.is_some()
            && self.ground_motion.is_some()
            && self.ground_blend.is_some()
            && self.finish_motion.is_some()
            && self.finish_blend.is_some()
            && self.air_motion.is_some()
            && self.air_blend.is_some()
            && self.voice.is_some()
            && self.voice_finisher.is_some()
            && self.voice_self.is_some()
    }

    fn validate(&self) -> Result<(), ListPatchError> {
        if let Some(file_name) = &self.file_name {
            validate_file_name(file_name)?;
        }
        for (name, value) in [
            ("Voice", self.voice),
            ("VoiceFinisher", self.voice_finisher),
            ("VoiceSelf", self.voice_self),
        ] {
            if value.is_some_and(|value| !(-1..=u8::MAX.into()).contains(&value)) {
                return Err(ListPatchError::InvalidMagicPatch(format!(
                    "magic ({}, {}, {}) {name} must be -1 or an unsigned byte",
                    self.id, self.level, self.world
                )));
            }
        }
        Ok(())
    }
}

fn validate_file_name(value: &str) -> Result<(), ListPatchError> {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() >= FILE_NAME_BYTES {
        return Err(ListPatchError::InvalidMagicPatch(
            "FileName must contain between 1 and 31 bytes".into(),
        ));
    }
    if !bytes.iter().all(|byte| (0x20..=0x7e).contains(byte)) {
        return Err(ListPatchError::InvalidMagicPatch(
            "FileName must contain printable ASCII only".into(),
        ));
    }
    Ok(())
}

fn write_file_name(output: &mut [u8], offset: usize, value: &str) {
    output[offset..offset + FILE_NAME_BYTES].fill(0);
    output[offset..offset + value.len()].copy_from_slice(value.as_bytes());
}

fn encode_voice(value: i16) -> u8 {
    if value == -1 { u8::MAX } else { value as u8 }
}

/// Applies bounded partial edits to the documented KH2 magic table.
///
/// Records are selected by the complete `(Id, Level, World)` key. Existing
/// records retain their order, padding, and undeclared fields. Complete new
/// records are appended in ascending key order with zero padding.
pub fn patch_magic_table(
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
        return Err(ListPatchError::InvalidMagicTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 1 {
        return Err(ListPatchError::InvalidMagicTable("unexpected file type"));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidMagicTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidMagicTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<MagicEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidMagicPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidMagicPatch(
            "at least one magic edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidMagicPatch(
            "too many magic edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let key = (original[offset], original[offset + 1], original[offset + 2]);
        if offsets.insert(key, offset).is_some() {
            return Err(ListPatchError::InvalidMagicTable(
                "duplicate Id, Level, and World key",
            ));
        }
    }

    let mut patches = BTreeMap::new();
    for edit in edits {
        cancelled(cancel)?;
        edit.validate()?;
        let key = edit.key();
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidMagicPatch(format!(
                "magic ({}, {}, {}) does not change any field",
                key.0, key.1, key.2
            )));
        }
        if !offsets.contains_key(&key) && !edit.is_complete() {
            return Err(ListPatchError::InvalidMagicPatch(format!(
                "new magic ({}, {}, {}) must declare every data field",
                key.0, key.1, key.2
            )));
        }
        if patches.insert(key, edit).is_some() {
            return Err(ListPatchError::InvalidMagicPatch(format!(
                "duplicate magic key ({}, {}, {})",
                key.0, key.1, key.2
            )));
        }
    }

    let added = patches
        .keys()
        .filter(|key| !offsets.contains_key(key))
        .count();
    let output_count = count
        .checked_add(added)
        .ok_or(ListPatchError::InvalidMagicTable("count overflow"))?;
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
        if let Some(value) = edit.item {
            write_u16(&mut output, offset + 36, value);
        }
        if let Some(value) = edit.command {
            write_u16(&mut output, offset + 38, value);
        }
        for (field_offset, value) in [
            (40, edit.ground_motion),
            (42, edit.ground_blend),
            (44, edit.finish_motion),
            (46, edit.finish_blend),
            (48, edit.air_motion),
            (50, edit.air_blend),
        ] {
            if let Some(value) = value {
                output[offset + field_offset..offset + field_offset + 2]
                    .copy_from_slice(&value.to_le_bytes());
            }
        }
        for (field_offset, value) in [
            (52, edit.voice),
            (53, edit.voice_finisher),
            (54, edit.voice_self),
        ] {
            if let Some(value) = value {
                output[offset + field_offset] = encode_voice(value);
            }
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(key: MagicKey, file_name: &str, marker: u8) -> [u8; ENTRY_BYTES] {
        let mut record = [0_u8; ENTRY_BYTES];
        record[0] = key.0;
        record[1] = key.1;
        record[2] = key.2;
        record[3] = marker;
        write_file_name(&mut record, 4, file_name);
        write_u16(&mut record, 36, 10);
        write_u16(&mut record, 38, 20);
        record[40..42].copy_from_slice(&(-2_i16).to_le_bytes());
        record[42..44].copy_from_slice(&3_i16.to_le_bytes());
        record[44..46].copy_from_slice(&4_i16.to_le_bytes());
        record[46..48].copy_from_slice(&5_i16.to_le_bytes());
        record[48..50].copy_from_slice(&6_i16.to_le_bytes());
        record[50..52].copy_from_slice(&7_i16.to_le_bytes());
        record[52..55].copy_from_slice(&[8, 9, 10]);
        record[55] = marker;
        record
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES];
        write_u32(&mut bytes, 0, 1);
        write_u32(&mut bytes, 4, 2);
        bytes.extend_from_slice(&record((0, 1, 0), "magic/FIRE_1.mag", 0xaa));
        bytes.extend_from_slice(&record((0, 1, 10), "magic/FIRE_1x.mag", 0xbb));
        bytes
    }

    const COMPLETE: &str = "FileName: magic/NEW.mag, Item: 1, Command: 2, GroundMotion: -3, GroundBlend: 4, FinishMotion: 5, FinishBlend: 6, AirMotion: 7, AirBlend: 8, Voice: 9, VoiceFinisher: 10, VoiceSelf: -1";

    #[test]
    fn patches_one_complete_key_and_preserves_undeclared_bytes() {
        let original = fixture();
        let output = patch_magic_table(
            &original,
            b"- { Id: 0, Level: 1, World: 10, Command: 99, VoiceSelf: -1 }",
            &|| false,
        )
        .unwrap();
        assert_eq!(
            &output[..HEADER_BYTES + ENTRY_BYTES],
            &original[..HEADER_BYTES + ENTRY_BYTES]
        );
        let offset = HEADER_BYTES + ENTRY_BYTES;
        assert_eq!(
            u16::from_le_bytes(output[offset + 38..offset + 40].try_into().unwrap()),
            99
        );
        assert_eq!(output[offset + 54], 255);
        assert_eq!(output[offset + 3], 0xbb);
        assert_eq!(output[offset + 55], 0xbb);
    }

    #[test]
    fn appends_complete_records_in_key_order_with_zero_padding() {
        let yaml = format!(
            "- {{ Id: 2, Level: 1, World: 0, {COMPLETE} }}\n- {{ Id: 1, Level: 3, World: 10, {COMPLETE} }}\n"
        );
        let output = patch_magic_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        let first = HEADER_BYTES + ENTRY_BYTES * 2;
        let second = first + ENTRY_BYTES;
        assert_eq!(&output[first..first + 3], &[1, 3, 10]);
        assert_eq!(&output[second..second + 3], &[2, 1, 0]);
        assert_eq!(output[first + 3], 0);
        assert_eq!(output[first + 55], 0);
        assert_eq!(output[first + 54], 255);
    }

    #[test]
    fn rejects_invalid_tables() {
        let mut wrong_type = fixture();
        wrong_type[0] = 2;
        let mut duplicate = fixture();
        duplicate[HEADER_BYTES + ENTRY_BYTES..HEADER_BYTES + ENTRY_BYTES + 3]
            .copy_from_slice(&[0, 1, 0]);
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [wrong_type, duplicate, fixture()[..119].to_vec(), trailing] {
            assert!(matches!(
                patch_magic_table(
                    &invalid,
                    b"- { Id: 0, Level: 1, World: 0, Item: 2 }",
                    &|| false
                ),
                Err(ListPatchError::InvalidMagicTable(_))
            ));
        }
    }

    #[test]
    fn rejects_invalid_patches_and_observes_limits_and_cancellation() {
        for yaml in [
            b"[]".as_slice(),
            b"- { Id: 0, Level: 1, World: 0 }".as_slice(),
            b"- { Id: 3, Level: 1, World: 0, Item: 2 }".as_slice(),
            b"- { Id: 0, Level: 1, World: 0, Item: 2 }\n- { Id: 0, Level: 1, World: 0, Command: 3 }".as_slice(),
            b"- { Id: 0, Level: 1, World: 0, Extra: 2 }".as_slice(),
            b"- { Id: 256, Level: 1, World: 0, Item: 2 }".as_slice(),
            b"- { Id: 0, Level: 1, World: 0, Voice: -2 }".as_slice(),
            b"- { Id: 0, Level: 1, World: 0, Voice: 256 }".as_slice(),
            b"- { Id: 0, Level: 1, World: 0, FileName: '' }".as_slice(),
            b"- { Id: 0, Level: 1, World: 0, FileName: '12345678901234567890123456789012' }".as_slice(),
            "- { Id: 0, Level: 1, World: 0, FileName: 'magic/é.mag' }".as_bytes(),
        ] {
            assert!(matches!(
                patch_magic_table(&fixture(), yaml, &|| false),
                Err(ListPatchError::InvalidMagicPatch(_))
            ));
        }
        assert_eq!(
            patch_magic_table(
                &fixture(),
                b"- { Id: 0, Level: 1, World: 0, Item: 2 }",
                &|| true
            ),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_magic_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_magic_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        let too_many = "- { Id: 0, Level: 1, World: 0, Item: 2 }\n".repeat(MAX_PATCH_ENTRIES + 1);
        assert!(matches!(
            patch_magic_table(&fixture(), too_many.as_bytes(), &|| false),
            Err(ListPatchError::InvalidMagicPatch(_))
        ));
    }
}
