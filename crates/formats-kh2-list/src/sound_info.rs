use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::BTreeMap;

const HEADER_BYTES: usize = 4;
const ENTRY_BYTES: usize = 24;
const NO_VALUE: u16 = u16::MAX;

macro_rules! sound_info_fields {
    ($macro:ident) => {
        $macro! {
            (reverb, "Reverb", 0),
            (rate, "Rate", 2),
            (environment_wav, "EnvironmentWAV", 4),
            (environment_seb, "EnvironmentSEB", 6),
            (environment_number, "EnvironmentNUMBER", 8),
            (environment_spot, "EnvironmentSPOT", 10),
            (footstep_wav, "FootstepWAV", 12),
            (footstep_sora, "FootstepSORA", 14),
            (footstep_donald, "FootstepDONALD", 16),
            (footstep_goofy, "FootstepGOOFY", 18),
            (footstep_world_friend, "FootstepWORLDFRIEND", 20),
            (footstep_other, "FootstepOTHER", 22)
        }
    };
}

macro_rules! define_sound_info_edit {
    ($(($field:ident, $yaml:literal, $offset:expr)),+ $(,)?) => {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct SoundInfoEdit {
            #[serde(rename = "Index")]
            index: u32,
            $(
                #[serde(default, rename = $yaml)]
                $field: Option<i64>,
            )+
        }

        impl SoundInfoEdit {
            fn changes_record(&self) -> bool {
                false $(|| self.$field.is_some())+
            }

            fn has_complete_legacy_record(&self) -> bool {
                self.reverb.is_some()
                    && self.rate.is_some()
                    && self.environment_wav.is_some()
                    && self.environment_seb.is_some()
                    && self.environment_number.is_some()
                    && self.footstep_wav.is_some()
                    && self.footstep_sora.is_some()
                    && self.footstep_donald.is_some()
                    && self.footstep_goofy.is_some()
                    && self.footstep_world_friend.is_some()
                    && self.footstep_other.is_some()
            }

            fn validate(&self) -> Result<(), ListPatchError> {
                $(
                    if let Some(value) = self.$field {
                        encode_word(value, $yaml)?;
                    }
                )+
                Ok(())
            }

            fn apply(&self, output: &mut [u8], offset: usize) -> Result<(), ListPatchError> {
                $(
                    if let Some(value) = self.$field {
                        write_u16(output, offset + $offset, encode_word(value, $yaml)?);
                    }
                )+
                Ok(())
            }
        }
    };
}

sound_info_fields!(define_sound_info_edit);

fn encode_word(value: i64, field: &'static str) -> Result<u16, ListPatchError> {
    if (i16::MIN as i64..=u16::MAX as i64).contains(&value) {
        Ok(value as u16)
    } else {
        Err(ListPatchError::InvalidSoundInfoPatch(format!(
            "{field} must fit a signed or unsigned 16-bit word"
        )))
    }
}

/// Applies bounded edits to one world entry in the documented KH2 sound-info archive.
///
/// The input table is an exact little-endian count followed by fixed 24-byte records.
/// Existing records retain their order and omitted fields. New records may only be
/// appended sequentially and must declare every field exposed by the legacy format;
/// the native-only environment-spot word defaults to the observed `0xffff` sentinel.
pub fn patch_sound_info_table(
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
        return Err(ListPatchError::InvalidSoundInfoTable("truncated header"));
    }

    let count = u32::from_le_bytes(original[..4].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidSoundInfoTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidSoundInfoTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<SoundInfoEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidSoundInfoPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidSoundInfoPatch(
            "at least one sound-info edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidSoundInfoPatch(
            "too many sound-info edits".into(),
        ));
    }

    let mut patches = BTreeMap::new();
    for edit in edits {
        cancelled(cancel)?;
        let index = usize::try_from(edit.index).map_err(|_| {
            ListPatchError::InvalidSoundInfoPatch("Index cannot be represented".into())
        })?;
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidSoundInfoPatch(format!(
                "sound-info index {index} does not change any field"
            )));
        }
        edit.validate()?;
        if index >= count && !edit.has_complete_legacy_record() {
            return Err(ListPatchError::InvalidSoundInfoPatch(format!(
                "new sound-info index {index} must declare every legacy field"
            )));
        }
        if patches.insert(index, edit).is_some() {
            return Err(ListPatchError::InvalidSoundInfoPatch(format!(
                "duplicate sound-info index {index}"
            )));
        }
    }

    let additions = patches.keys().filter(|index| **index >= count).count();
    for (offset, index) in patches.keys().filter(|index| **index >= count).enumerate() {
        if *index != count + offset {
            return Err(ListPatchError::InvalidSoundInfoPatch(
                "new sound-info indexes must append sequentially without gaps".into(),
            ));
        }
    }
    let output_count = count
        .checked_add(additions)
        .ok_or(ListPatchError::InvalidSoundInfoTable("count overflow"))?;
    let output_len = output_count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_count > u32::MAX as usize || output_len > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = original.to_vec();
    output.resize(output_len, 0);
    write_u32(&mut output, 0, output_count as u32);
    for (index, edit) in patches {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        if index >= count {
            write_u16(&mut output, offset + 10, NO_VALUE);
        }
        edit.apply(&mut output, offset)?;
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn fixture(count: u32) -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES + count as usize * ENTRY_BYTES];
        write_u32(&mut bytes, 0, count);
        for index in 0..count as usize {
            for word in 0..ENTRY_BYTES / 2 {
                write_u16(
                    &mut bytes,
                    HEADER_BYTES + index * ENTRY_BYTES + word * 2,
                    (index * 100 + word) as u16,
                );
            }
        }
        bytes
    }

    #[test]
    fn patches_selected_words_and_preserves_omitted_bytes() {
        let original = fixture(2);
        let output = patch_sound_info_table(
            &original,
            b"- Index: 1\n  Reverb: -1\n  FootstepOTHER: 65535\n",
            &|| false,
        )
        .unwrap();
        let offset = HEADER_BYTES + ENTRY_BYTES;
        assert_eq!(&output[..offset], &original[..offset]);
        assert_eq!(&output[offset..offset + 2], &u16::MAX.to_le_bytes());
        assert_eq!(
            &output[offset + 2..offset + 22],
            &original[offset + 2..offset + 22]
        );
        assert_eq!(&output[offset + 22..offset + 24], &u16::MAX.to_le_bytes());
    }

    #[test]
    fn appends_complete_records_in_index_order() {
        let yaml = b"\
- Index: 2\n  Reverb: 1\n  Rate: 2\n  EnvironmentWAV: 3\n  EnvironmentSEB: 4\n  EnvironmentNUMBER: 5\n  EnvironmentSPOT: 6\n  FootstepWAV: 7\n  FootstepSORA: 8\n  FootstepDONALD: 9\n  FootstepGOOFY: 10\n  FootstepWORLDFRIEND: 11\n  FootstepOTHER: 12\n\
- Index: 1\n  Reverb: -1\n  Rate: 22\n  EnvironmentWAV: 23\n  EnvironmentSEB: 24\n  EnvironmentNUMBER: 25\n  FootstepWAV: 27\n  FootstepSORA: 28\n  FootstepDONALD: 29\n  FootstepGOOFY: 30\n  FootstepWORLDFRIEND: 31\n  FootstepOTHER: 32\n";
        let output = patch_sound_info_table(&fixture(1), yaml, &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[..4].try_into().unwrap()), 3);
        let first_new = HEADER_BYTES + ENTRY_BYTES;
        assert_eq!(
            u16::from_le_bytes(output[first_new..first_new + 2].try_into().unwrap()),
            u16::MAX
        );
        assert_eq!(
            u16::from_le_bytes(output[first_new + 10..first_new + 12].try_into().unwrap()),
            NO_VALUE
        );
        let second_new = first_new + ENTRY_BYTES;
        assert_eq!(
            u16::from_le_bytes(output[second_new..second_new + 2].try_into().unwrap()),
            1
        );
        assert_eq!(
            u16::from_le_bytes(output[second_new + 10..second_new + 12].try_into().unwrap()),
            6
        );
    }

    #[test]
    fn rejects_malformed_tables_and_invalid_patches() {
        let complete = fixture(2);
        for length in 0..complete.len() {
            assert!(matches!(
                patch_sound_info_table(&complete[..length], b"- Index: 0\n  Rate: 1\n", &|| {
                    false
                }),
                Err(ListPatchError::InvalidSoundInfoTable(_))
            ));
        }
        let mut trailing = fixture(1);
        trailing.push(0);
        let huge_count = u32::MAX.to_le_bytes();
        for invalid in [&trailing[..], &huge_count[..]] {
            assert!(matches!(
                patch_sound_info_table(invalid, b"- Index: 0\n  Rate: 1\n", &|| false),
                Err(ListPatchError::InvalidSoundInfoTable(_))
            ));
        }

        for yaml in [
            "[]",
            "- Index: 0",
            "- Index: 0\n  Unknown: 1",
            "- Index: 0\n  Rate: 65536",
            "- Index: 0\n  Rate: -32769",
            "- Index: 0\n  Rate: 1\n- Index: 0\n  Rate: 2",
            "- Index: 2\n  Rate: 1",
            "- Index: 2\n  Reverb: 1\n  Rate: 2\n  EnvironmentWAV: 3\n  EnvironmentSEB: 4\n  EnvironmentNUMBER: 5\n  FootstepWAV: 7\n  FootstepSORA: 8\n  FootstepDONALD: 9\n  FootstepGOOFY: 10\n  FootstepWORLDFRIEND: 11\n  FootstepOTHER: 12",
        ] {
            assert!(
                matches!(
                    patch_sound_info_table(&fixture(1), yaml.as_bytes(), &|| false),
                    Err(ListPatchError::InvalidSoundInfoPatch(_))
                ),
                "{yaml}"
            );
        }

        let mut excessive = String::new();
        for index in 0..=MAX_PATCH_ENTRIES {
            excessive.push_str(&format!("- Index: {index}\n  Rate: 1\n"));
        }
        assert!(matches!(
            patch_sound_info_table(&fixture(1), excessive.as_bytes(), &|| false),
            Err(ListPatchError::InvalidSoundInfoPatch(_))
        ));
    }

    #[test]
    fn enforces_bounds_and_cancellation_without_mutating_input() {
        let original = fixture(1);
        let snapshot = original.clone();
        assert_eq!(
            patch_sound_info_table(&original, b"- Index: 0\n  Rate: 1\n", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(original, snapshot);
        assert_eq!(
            patch_sound_info_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_sound_info_table(&fixture(1), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );

        let checks = Cell::new(0_u32);
        let result = patch_sound_info_table(
            &fixture(1),
            b"- Index: 0\n  Reverb: 1\n  Rate: 2\n",
            &|| {
                let next = checks.get() + 1;
                checks.set(next);
                next > 3
            },
        );
        assert_eq!(result, Err(ListPatchError::Cancelled));
    }
}
