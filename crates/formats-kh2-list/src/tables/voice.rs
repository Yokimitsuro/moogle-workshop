//! The voices that a character says in battle.

use serde::Deserialize;

use crate::error::ListPatchError;
use crate::records::{RecordEdit, fields, patch_records};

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
    priority: Option<u8>,
    voices: Option<[VoiceSlot; VOICE_SLOTS]>,
    reserved: Option<u8>,
}

fields!(VoiceEdit {
    priority: 2,
    reserved: 3,
});

impl RecordEdit for VoiceEdit {
    type Key = VoiceKey;

    const NAME: &'static str = "voice";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidVoiceTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidVoicePatch;

    fn key(&self) -> Self::Key {
        (self.character_id, self.id)
    }

    fn read_key(record: &[u8]) -> Self::Key {
        (record[0], record[1])
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        (record[0], record[1]) = key;
    }

    fn changes_record(&self) -> bool {
        self.declares_any() || self.voices.is_some()
    }

    fn is_complete(&self) -> bool {
        self.declares_all() && self.voices.is_some()
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        for (index, voice) in self.voices.iter().flatten().enumerate() {
            record[4 + index * 2] = voice.vsb_index as u8;
            record[5 + index * 2] = voice.weight as u8;
        }
        Ok(())
    }
}

/// Changes the voices. Records are chosen by `CharacterId` and `Id`, and `Voices` always
/// has its five values.
pub fn patch_voice_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<VoiceEdit>(original, patch_yaml, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::write_u32;
    use crate::limits::{MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES};
    use crate::records::HEADER_BYTES;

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
