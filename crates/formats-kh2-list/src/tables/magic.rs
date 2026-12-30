//! The magic of each level and world.

use serde::Deserialize;

use crate::bytes::{check_file_name, put, put_file_name};
use crate::error::ListPatchError;
use crate::records::{RecordEdit, fields, patch_records};

const ENTRY_BYTES: usize = 56;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct MagicEdit {
    id: u8,
    level: u8,
    world: u8,
    file_name: Option<String>,
    item: Option<u16>,
    command: Option<u16>,
    ground_motion: Option<i16>,
    ground_blend: Option<i16>,
    finish_motion: Option<i16>,
    finish_blend: Option<i16>,
    air_motion: Option<i16>,
    air_blend: Option<i16>,
    voice: Option<i16>,
    voice_finisher: Option<i16>,
    voice_self: Option<i16>,
}

fields!(MagicEdit {
    item: 36,
    command: 38,
    ground_motion: 40,
    ground_blend: 42,
    finish_motion: 44,
    finish_blend: 46,
    air_motion: 48,
    air_blend: 50,
});

impl MagicEdit {
    fn voices(&self) -> [(&'static str, usize, Option<i16>); 3] {
        [
            ("Voice", 52, self.voice),
            ("VoiceFinisher", 53, self.voice_finisher),
            ("VoiceSelf", 54, self.voice_self),
        ]
    }
}

impl RecordEdit for MagicEdit {
    type Key = (u8, u8, u8);

    const NAME: &'static str = "magic";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidMagicTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidMagicPatch;

    fn key(&self) -> Self::Key {
        (self.id, self.level, self.world)
    }

    fn read_key(record: &[u8]) -> Self::Key {
        (record[0], record[1], record[2])
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        (record[0], record[1], record[2]) = key;
    }

    fn check(&self) -> Result<(), String> {
        self.file_name.as_deref().map_or(Ok(()), check_file_name)?;
        for (name, _, value) in self.voices() {
            if value.is_some_and(|value| !(-1..=255).contains(&value)) {
                return Err(format!("{name} must be -1 or an unsigned byte"));
            }
        }
        Ok(())
    }

    fn changes_record(&self) -> bool {
        self.declares_any()
            || self.file_name.is_some()
            || self.voices().iter().any(|(.., value)| value.is_some())
    }

    fn is_complete(&self) -> bool {
        self.declares_all()
            && self.file_name.is_some()
            && self.voices().iter().all(|(.., value)| value.is_some())
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        put_file_name(record, 4, self.file_name.as_deref());
        for (_, offset, value) in self.voices() {
            // No voice is -1, which is the byte 255.
            put(record, offset, value.map(|value| value as u8));
        }
        Ok(())
    }
}

/// Changes the magic. Records are chosen by `Id`, `Level` and `World`.
pub fn patch_magic_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<MagicEdit>(original, patch_yaml, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::{write_u16, write_u32};
    use crate::limits::{MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES};
    use crate::records::HEADER_BYTES;

    fn record(key: (u8, u8, u8), file_name: &str, marker: u8) -> [u8; ENTRY_BYTES] {
        let mut record = [0_u8; ENTRY_BYTES];
        record[0] = key.0;
        record[1] = key.1;
        record[2] = key.2;
        record[3] = marker;
        put_file_name(&mut record, 4, Some(file_name));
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
