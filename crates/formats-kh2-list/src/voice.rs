use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 14;
const VOICE_SLOTS: usize = 5;

type VoiceKey = (u8, u8);

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct VoiceSlot {
    vsb_index: i8,
    weight: i8,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct VoiceEdit {
    id: u8,
    character_id: u8,
    #[serde(default)]
    priority: Option<u8>,
    #[serde(default)]
    voices: Option<[VoiceSlot; VOICE_SLOTS]>,
    #[serde(default)]
    reserved: Option<u8>,
}

impl VoiceEdit {
    const fn key(&self) -> VoiceKey {
        (self.character_id, self.id)
    }

    const fn changes_record(&self) -> bool {
        self.priority.is_some() || self.voices.is_some() || self.reserved.is_some()
    }

    const fn is_complete(&self) -> bool {
        self.priority.is_some() && self.voices.is_some() && self.reserved.is_some()
    }
}

/// Applies bounded partial edits to the documented KH2 voice table.
///
/// Records are selected by the complete `(CharacterId, Id)` key. Existing
/// records retain their order and omitted fields. Complete new records append
/// in ascending key order. A declared `Voices` field always contains exactly
/// the five fixed voice/weight pairs present in the binary record.
pub fn patch_voice_table(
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
        return Err(ListPatchError::InvalidVoiceTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 1 {
        return Err(ListPatchError::InvalidVoiceTable("unexpected file type"));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidVoiceTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidVoiceTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<VoiceEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidVoicePatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidVoicePatch(
            "at least one voice edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidVoicePatch(
            "too many voice edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let key = (original[offset], original[offset + 1]);
        if offsets.insert(key, offset).is_some() {
            return Err(ListPatchError::InvalidVoiceTable(
                "duplicate CharacterId and Id key",
            ));
        }
    }

    let mut patches = BTreeMap::new();
    for edit in edits {
        cancelled(cancel)?;
        let key = edit.key();
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidVoicePatch(format!(
                "voice {key:?} does not change any field"
            )));
        }
        if !offsets.contains_key(&key) && !edit.is_complete() {
            return Err(ListPatchError::InvalidVoicePatch(format!(
                "new voice {key:?} must declare Priority, Voices, and Reserved"
            )));
        }
        if patches.insert(key, edit).is_some() {
            return Err(ListPatchError::InvalidVoicePatch(format!(
                "duplicate voice key {key:?}"
            )));
        }
    }

    let additions = patches
        .keys()
        .filter(|key| !offsets.contains_key(key))
        .count();
    let output_count = count
        .checked_add(additions)
        .ok_or(ListPatchError::InvalidVoiceTable("count overflow"))?;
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
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for (key, edit) in patches {
        cancelled(cancel)?;
        let offset = offsets[&key];
        if let Some(priority) = edit.priority {
            output[offset + 2] = priority;
        }
        if let Some(reserved) = edit.reserved {
            output[offset + 3] = reserved;
        }
        if let Some(voices) = edit.voices {
            for (index, voice) in voices.into_iter().enumerate() {
                let voice_offset = offset + 4 + index * 2;
                output[voice_offset] = voice.vsb_index as u8;
                output[voice_offset + 1] = voice.weight as u8;
            }
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(key: VoiceKey, priority: u8, reserved: u8, marker: i8) -> [u8; ENTRY_BYTES] {
        let mut record = [0_u8; ENTRY_BYTES];
        record[0] = key.0;
        record[1] = key.1;
        record[2] = priority;
        record[3] = reserved;
        for index in 0..VOICE_SLOTS {
            record[4 + index * 2] = (marker + index as i8) as u8;
            record[5 + index * 2] = (10 + index as i8) as u8;
        }
        record
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES];
        write_u32(&mut bytes, 0, 1);
        write_u32(&mut bytes, 4, 2);
        bytes.extend_from_slice(&record((1, 26), 1, 0xaa, -1));
        bytes.extend_from_slice(&record((2, 26), 2, 0xbb, 5));
        bytes
    }

    const FIVE_VOICES: &str = "[{ VsbIndex: 5, Weight: 100 }, { VsbIndex: -1, Weight: 0 }, { VsbIndex: -1, Weight: 0 }, { VsbIndex: -1, Weight: 0 }, { VsbIndex: 6, Weight: 5 }]";

    #[test]
    fn patches_complete_key_and_preserves_omitted_fields() {
        let original = fixture();
        let output = patch_voice_table(
            &original,
            b"- { Id: 26, CharacterId: 2, Priority: 99 }",
            &|| false,
        )
        .unwrap();
        assert_eq!(
            &output[..HEADER_BYTES + ENTRY_BYTES],
            &original[..HEADER_BYTES + ENTRY_BYTES]
        );
        let offset = HEADER_BYTES + ENTRY_BYTES;
        assert_eq!(output[offset + 2], 99);
        assert_eq!(output[offset + 3], 0xbb);
        assert_eq!(
            &output[offset + 4..offset + ENTRY_BYTES],
            &original[offset + 4..offset + ENTRY_BYTES]
        );
    }

    #[test]
    fn appends_complete_records_in_deterministic_key_order() {
        let yaml = format!(
            "- {{ Id: 7, CharacterId: 9, Priority: 3, Voices: {FIVE_VOICES}, Reserved: 4 }}\n- {{ Id: 8, CharacterId: 3, Priority: 5, Voices: {FIVE_VOICES}, Reserved: 6 }}"
        );
        let output = patch_voice_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        let first = HEADER_BYTES + ENTRY_BYTES * 2;
        let second = first + ENTRY_BYTES;
        assert_eq!(&output[first..first + 4], &[3, 8, 5, 6]);
        assert_eq!(&output[second..second + 4], &[9, 7, 3, 4]);
        assert_eq!(
            &output[first + 4..first + 14],
            &[5, 100, 255, 0, 255, 0, 255, 0, 6, 5]
        );
    }

    #[test]
    fn rejects_invalid_tables() {
        let mut wrong_type = fixture();
        wrong_type[0] = 2;
        let mut duplicate = fixture();
        duplicate[HEADER_BYTES + ENTRY_BYTES] = 1;
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [wrong_type, duplicate, fixture()[..35].to_vec(), trailing] {
            assert!(matches!(
                patch_voice_table(
                    &invalid,
                    b"- { Id: 26, CharacterId: 1, Priority: 2 }",
                    &|| false
                ),
                Err(ListPatchError::InvalidVoiceTable(_))
            ));
        }
    }

    #[test]
    fn rejects_invalid_patches_limits_and_cancellation() {
        let invalid = [
            "[]".to_owned(),
            "- { Id: 26, CharacterId: 1 }".to_owned(),
            "- { Id: 27, CharacterId: 1, Priority: 2 }".to_owned(),
            "- { Id: 26, CharacterId: 1, Priority: 2 }\n- { Id: 26, CharacterId: 1, Reserved: 3 }".to_owned(),
            "- { Id: 26, CharacterId: 1, Extra: 2 }".to_owned(),
            "- { Id: 256, CharacterId: 1, Priority: 2 }".to_owned(),
            "- { Id: 26, CharacterId: 1, Voices: [{ VsbIndex: 1, Weight: 2 }] }".to_owned(),
            "- { Id: 26, CharacterId: 1, Voices: [{ VsbIndex: 1, Weight: 2 }, { VsbIndex: 2, Weight: 3 }, { VsbIndex: 3, Weight: 4 }, { VsbIndex: 4, Weight: 5 }, { VsbIndex: 5, Weight: 6 }, { VsbIndex: 6, Weight: 7 }] }".to_owned(),
            "- { Id: 26, CharacterId: 1, Voices: [{ VsbIndex: -129, Weight: 2 }, { VsbIndex: 2, Weight: 3 }, { VsbIndex: 3, Weight: 4 }, { VsbIndex: 4, Weight: 5 }, { VsbIndex: 5, Weight: 6 }] }".to_owned(),
        ];
        for yaml in invalid {
            assert!(matches!(
                patch_voice_table(&fixture(), yaml.as_bytes(), &|| false),
                Err(ListPatchError::InvalidVoicePatch(_))
            ));
        }
        assert_eq!(
            patch_voice_table(
                &fixture(),
                b"- { Id: 26, CharacterId: 1, Priority: 2 }",
                &|| true
            ),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_voice_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_voice_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        let too_many = "- { Id: 26, CharacterId: 1, Priority: 2 }\n".repeat(MAX_PATCH_ENTRIES + 1);
        assert!(matches!(
            patch_voice_table(&fixture(), too_many.as_bytes(), &|| false),
            Err(ListPatchError::InvalidVoicePatch(_))
        ));
    }
}
