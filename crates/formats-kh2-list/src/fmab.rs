use super::{ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled};
use serde::Deserialize;
use std::collections::BTreeMap;

const COUNT_BYTES: usize = 4;
const ENTRY_BYTES: usize = 17 * 4;

macro_rules! fmab_fields {
    ($macro:ident) => {
        $macro! {
            (high_jump_height, "HighJumpHeight"),
            (air_dodge_height, "AirDodgeHeight"),
            (air_dodge_speed, "AirDodgeSpeed"),
            (air_slide_time, "AirSlideTime"),
            (air_slide_speed, "AirSlideSpeed"),
            (air_slide_brake, "AirSlideBrake"),
            (air_slide_stop_brake, "AirSlideStopBrake"),
            (air_slide_invulnerable_frames, "AirSlideInvulnerableFrames"),
            (glide_speed, "GlideSpeed"),
            (glide_fall_ratio, "GlideFallRatio"),
            (glide_fall_height, "GlideFallHeight"),
            (glide_fall_max, "GlideFallMax"),
            (glide_acceleration, "GlideAcceleration"),
            (glide_start_height, "GlideStartHeight"),
            (glide_end_height, "GlideEndHeight"),
            (glide_turn_speed, "GlideTurnSpeed"),
            (dodge_roll_invulnerable_frames, "DodgeRollInvulnerableFrames")
        }
    };
}

macro_rules! define_record {
    ($(($field:ident, $yaml:literal)),+ $(,)?) => {
        #[derive(Debug, Default, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        struct FmabRecord {
            $(#[serde(rename = $yaml)] $field: f32,)+
        }

        impl FmabRecord {
            fn validate(&self) -> Result<(), ListPatchError> {
                $(
                    if !self.$field.is_finite() {
                        return Err(ListPatchError::InvalidFmabPatch(format!(
                            "{} must be finite",
                            $yaml
                        )));
                    }
                )+
                Ok(())
            }

            fn write(&self, output: &mut [u8], offset: usize) {
                let mut cursor = offset;
                $(
                    output[cursor..cursor + 4].copy_from_slice(&self.$field.to_le_bytes());
                    cursor += 4;
                )+
                debug_assert_eq!(cursor, offset + ENTRY_BYTES);
            }
        }
    };
}

fmab_fields!(define_record);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexedPatch {
    #[serde(rename = "Entries")]
    entries: BTreeMap<usize, FmabRecord>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum FmabPatch {
    Sequential(Vec<FmabRecord>),
    Indexed(IndexedPatch),
}

fn checked_header_bytes(count: usize) -> Option<usize> {
    count.checked_mul(4)?.checked_add(COUNT_BYTES)
}

fn checked_table_bytes(count: usize) -> Option<usize> {
    checked_header_bytes(count)?.checked_add(count.checked_mul(ENTRY_BYTES)?)
}

fn validate_table(original: &[u8]) -> Result<(usize, usize), ListPatchError> {
    if original.len() < COUNT_BYTES {
        return Err(ListPatchError::InvalidFmabTable("truncated count"));
    }
    let count = usize::try_from(u32::from_le_bytes(
        original[..4].try_into().expect("fixed count"),
    ))
    .map_err(|_| ListPatchError::InvalidFmabTable("count cannot be represented"))?;
    if count > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidFmabTable(
            "entry count exceeds the supported limit",
        ));
    }
    let header = checked_header_bytes(count)
        .ok_or(ListPatchError::InvalidFmabTable("header length overflow"))?;
    if checked_table_bytes(count) != Some(original.len()) {
        return Err(ListPatchError::InvalidFmabTable(
            "unexpected record layout or trailing data",
        ));
    }
    for index in 0..count {
        let pointer_offset = COUNT_BYTES + index * 4;
        let pointer = usize::try_from(u32::from_le_bytes(
            original[pointer_offset..pointer_offset + 4]
                .try_into()
                .expect("validated pointer"),
        ))
        .map_err(|_| ListPatchError::InvalidFmabTable("pointer cannot be represented"))?;
        let expected = header + index * ENTRY_BYTES;
        if pointer != expected {
            return Err(ListPatchError::InvalidFmabTable(
                "non-canonical or overlapping record pointer",
            ));
        }
    }
    Ok((count, header))
}

/// Replaces complete records in the documented KH2 movement-ability table.
///
/// Sequential YAML addresses records from zero. The legacy `Entries` mapping
/// addresses explicit indexes. Missing record fields retain legacy zero
/// defaults, while malformed pointers and out-of-range indexes fail closed.
pub fn patch_fmab_table(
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
    let (count, header) = validate_table(original)?;
    let patch: FmabPatch = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidFmabPatch(error.to_string()))?;
    let entries: Vec<(usize, FmabRecord)> = match patch {
        FmabPatch::Sequential(records) => records.into_iter().enumerate().collect(),
        FmabPatch::Indexed(indexed) => indexed.entries.into_iter().collect(),
    };
    if entries.is_empty() {
        return Err(ListPatchError::InvalidFmabPatch(
            "at least one movement-ability record is required".into(),
        ));
    }
    if entries.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidFmabPatch(
            "too many movement-ability records".into(),
        ));
    }
    for (index, record) in &entries {
        cancelled(cancel)?;
        if *index >= count {
            return Err(ListPatchError::InvalidFmabPatch(format!(
                "record index {index} is outside the table"
            )));
        }
        record.validate()?;
    }

    let mut output = original.to_vec();
    for (index, record) in entries {
        cancelled(cancel)?;
        record.write(&mut output, header + index * ENTRY_BYTES);
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn fixture(count: usize) -> Vec<u8> {
        let header = checked_header_bytes(count).unwrap();
        let mut bytes = vec![0_u8; checked_table_bytes(count).unwrap()];
        bytes[..4].copy_from_slice(&(count as u32).to_le_bytes());
        for index in 0..count {
            let pointer = header + index * ENTRY_BYTES;
            bytes[4 + index * 4..8 + index * 4].copy_from_slice(&(pointer as u32).to_le_bytes());
            for field in 0..17 {
                let value = (index * 100 + field) as f32 + 0.5;
                let offset = pointer + field * 4;
                bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        bytes
    }

    fn read_float(bytes: &[u8], offset: usize) -> f32 {
        f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
    }

    #[test]
    fn sequential_patch_replaces_complete_records_with_legacy_zero_defaults() {
        let original = fixture(2);
        let header = checked_header_bytes(2).unwrap();
        let output = patch_fmab_table(
            &original,
            b"- HighJumpHeight: 178\n  AirDodgeHeight: 86\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(read_float(&output, header), 178.0);
        assert_eq!(read_float(&output, header + 4), 86.0);
        assert_eq!(read_float(&output, header + 8), 0.0);
        assert_eq!(
            &output[header + ENTRY_BYTES..],
            &original[header + ENTRY_BYTES..]
        );
    }

    #[test]
    fn indexed_patch_replaces_only_selected_complete_record() {
        let original = fixture(3);
        let header = checked_header_bytes(3).unwrap();
        let output = patch_fmab_table(
            &original,
            b"Entries:\n  2:\n    GlideSpeed: 12.5\n    DodgeRollInvulnerableFrames: 30\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(
            &output[..header + ENTRY_BYTES * 2],
            &original[..header + ENTRY_BYTES * 2]
        );
        assert_eq!(read_float(&output, header + ENTRY_BYTES * 2 + 8 * 4), 12.5);
        assert_eq!(read_float(&output, header + ENTRY_BYTES * 2 + 16 * 4), 30.0);
    }

    #[test]
    fn rejects_invalid_layouts_indexes_fields_and_non_finite_values() {
        let original = fixture(2);
        let mut wrong_pointer = original.clone();
        wrong_pointer[4..8].copy_from_slice(&0_u32.to_le_bytes());
        let mut trailing = original.clone();
        trailing.push(0);
        for invalid in [&original[..3], &wrong_pointer, &trailing] {
            assert!(matches!(
                patch_fmab_table(invalid, b"- HighJumpHeight: 1\n", &|| false),
                Err(ListPatchError::InvalidFmabTable(_))
            ));
        }
        for yaml in [
            "[]",
            "Entries: {}",
            "Entries:\n  2: { HighJumpHeight: 1 }",
            "- Unknown: 1",
            "- HighJumpHeight: .nan",
        ] {
            assert!(
                matches!(
                    patch_fmab_table(&original, yaml.as_bytes(), &|| false),
                    Err(ListPatchError::InvalidFmabPatch(_))
                ),
                "{yaml}"
            );
        }
    }

    #[test]
    fn enforces_bounds_and_cancellation_without_mutating_input() {
        let original = fixture(2);
        let snapshot = original.clone();
        assert_eq!(
            patch_fmab_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_fmab_table(&original, &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        assert_eq!(
            patch_fmab_table(&original, b"- HighJumpHeight: 1\n", &|| true),
            Err(ListPatchError::Cancelled)
        );
        let calls = Cell::new(0_u8);
        let result = patch_fmab_table(
            &original,
            b"- HighJumpHeight: 1\n- HighJumpHeight: 2\n",
            &|| {
                let next = calls.get() + 1;
                calls.set(next);
                next >= 4
            },
        );
        assert_eq!(result, Err(ListPatchError::Cancelled));
        assert_eq!(original, snapshot);
    }
}
