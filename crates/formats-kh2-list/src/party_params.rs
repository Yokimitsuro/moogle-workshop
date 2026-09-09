use super::{ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeSet;
use std::fmt;

const POINTER_COUNT: usize = 70;
const WORD_BYTES: usize = 4;
const HEADER_BYTES: usize = WORD_BYTES + POINTER_COUNT * WORD_BYTES;
const ENTRY_FLOATS: usize = 13;
const ENTRY_BYTES: usize = ENTRY_FLOATS * WORD_BYTES;

macro_rules! party_fields {
    ($macro:ident) => {
        $macro! {
            (walk_speed, "WalkSpeed"),
            (run_speed, "RunSpeed"),
            (jump_height, "JumpHeight"),
            (turn_speed, "TurnSpeed"),
            (hang_height, "HangHeight"),
            (hang_margin, "HangMargin"),
            (stun_time, "StunTime"),
            (mp_charge_time, "MpChargeTime"),
            (up_down_speed, "UpDownSpeed"),
            (dash_speed, "DashSpeed"),
            (acceleration, "Acceleration"),
            (brake, "Brake"),
            (subjective, "Subjective")
        }
    };
}

macro_rules! define_patch {
    ($(($field:ident, $yaml:literal)),+ $(,)?) => {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct PartyRecordPatch {
            $(#[serde(rename = $yaml)] $field: Option<f32>,)+
        }

        impl PartyRecordPatch {
            fn validate(&self, character: &str) -> Result<(), ListPatchError> {
                let mut fields = 0_usize;
                $(
                    if let Some(value) = self.$field {
                        fields += 1;
                        if !value.is_finite() {
                            return Err(ListPatchError::InvalidPartyParamsPatch(format!(
                                "{character}.{yaml} must be finite",
                                yaml = $yaml
                            )));
                        }
                    }
                )+
                if fields == 0 {
                    return Err(ListPatchError::InvalidPartyParamsPatch(format!(
                        "{character} must declare at least one field"
                    )));
                }
                Ok(())
            }

            fn apply(&self, output: &mut [u8], offset: usize) {
                let mut field_offset = offset;
                $(
                    if let Some(value) = self.$field {
                        output[field_offset..field_offset + WORD_BYTES]
                            .copy_from_slice(&value.to_le_bytes());
                    }
                    field_offset += WORD_BYTES;
                )+
                debug_assert_eq!(field_offset, offset + ENTRY_BYTES);
            }
        }
    };
}

party_fields!(define_patch);

fn character_slot(name: &str) -> Option<usize> {
    Some(
        match name {
            "Sora" => 0,
            "ValorForm" => 1,
            "WisdomForm" => 2,
            "MasterForm" => 3,
            "FinalForm" => 4,
            "AntiForm" => 5,
            "SoraLK" => 6,
            "SoraLM" => 7,
            "Donald" => 8,
            "DonaldLK" => 9,
            "DonaldLM" => 10,
            "Goofy" => 11,
            "GoofyLK" => 12,
            "Aladdin" => 13,
            "Auron" => 14,
            "Mulan" => 15,
            "Ping" => 16,
            "Tron" => 17,
            "Mickey" => 18,
            "Beast" => 19,
            "Jack" => 20,
            "Simba" => 21,
            "Sparrow" => 22,
            "Riku" => 23,
            "MagicCarpet" => 24,
            "LightCycle" => 25,
            "SoraDie" => 26,
            "Unknown1" => 27,
            "Unknown2" => 28,
            "GummiShip" => 29,
            "RedRocket" => 30,
            "Neverland" => 31,
            "Session" => 32,
            "LimitForm" => 33,
            _ => return None,
        } + 1,
    )
}

#[derive(Debug)]
struct PartyPatchEntry {
    character: String,
    pointer_slot: usize,
    patch: PartyRecordPatch,
}

#[derive(Debug)]
struct PartyParamsPatch(Vec<PartyPatchEntry>);

impl<'de> Deserialize<'de> for PartyParamsPatch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PatchVisitor;

        impl<'de> Visitor<'de> for PatchVisitor {
            type Value = PartyParamsPatch;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from documented character names to PRTY fields")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut names = BTreeSet::new();
                let mut entries = Vec::new();
                while let Some(character) = map.next_key::<String>()? {
                    if entries.len() >= MAX_PATCH_ENTRIES {
                        return Err(serde::de::Error::custom("too many PRTY character edits"));
                    }
                    if !names.insert(character.clone()) {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate PRTY character {character}"
                        )));
                    }
                    let pointer_slot = character_slot(&character).ok_or_else(|| {
                        serde::de::Error::custom(format!("unknown PRTY character {character}"))
                    })?;
                    entries.push(PartyPatchEntry {
                        character,
                        pointer_slot,
                        patch: map.next_value()?,
                    });
                }
                Ok(PartyParamsPatch(entries))
            }
        }

        deserializer.deserialize_map(PatchVisitor)
    }
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        bytes[offset..offset + WORD_BYTES]
            .try_into()
            .expect("validated word"),
    )
}

fn pointer_at(bytes: &[u8], slot: usize) -> Result<usize, ListPatchError> {
    usize::try_from(read_u32(bytes, WORD_BYTES + slot * WORD_BYTES))
        .map_err(|_| ListPatchError::InvalidPartyParamsTable("pointer cannot be represented"))
}

fn validate_table(original: &[u8]) -> Result<(), ListPatchError> {
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidPartyParamsTable(
            "truncated pointer table",
        ));
    }
    let count = usize::try_from(read_u32(original, 0))
        .map_err(|_| ListPatchError::InvalidPartyParamsTable("count cannot be represented"))?;
    if count != POINTER_COUNT {
        return Err(ListPatchError::InvalidPartyParamsTable(
            "expected exactly 70 pointer slots",
        ));
    }
    if pointer_at(original, 0)? != 0 {
        return Err(ListPatchError::InvalidPartyParamsTable(
            "reserved first pointer is not null",
        ));
    }

    let mut offsets = BTreeSet::new();
    for slot in 0..POINTER_COUNT {
        let pointer = pointer_at(original, slot)?;
        if pointer == 0 {
            continue;
        }
        let end = pointer
            .checked_add(ENTRY_BYTES)
            .ok_or(ListPatchError::InvalidPartyParamsTable("record overflow"))?;
        if pointer < HEADER_BYTES || !pointer.is_multiple_of(WORD_BYTES) || end > original.len() {
            return Err(ListPatchError::InvalidPartyParamsTable(
                "pointer is outside the aligned record region",
            ));
        }
        offsets.insert(pointer);
    }
    if offsets.is_empty() {
        return Err(ListPatchError::InvalidPartyParamsTable(
            "table contains no records",
        ));
    }
    for (index, offset) in offsets.iter().copied().enumerate() {
        if offset != HEADER_BYTES + index * ENTRY_BYTES {
            return Err(ListPatchError::InvalidPartyParamsTable(
                "records are not canonical and contiguous",
            ));
        }
    }
    if HEADER_BYTES + offsets.len() * ENTRY_BYTES != original.len() {
        return Err(ListPatchError::InvalidPartyParamsTable(
            "unexpected trailing record data",
        ));
    }
    for offset in offsets {
        for field in 0..ENTRY_FLOATS {
            let start = offset + field * WORD_BYTES;
            let value = f32::from_le_bytes(
                original[start..start + WORD_BYTES]
                    .try_into()
                    .expect("validated field"),
            );
            if !value.is_finite() {
                return Err(ListPatchError::InvalidPartyParamsTable(
                    "record contains a non-finite value",
                ));
            }
        }
    }
    Ok(())
}

/// Applies bounded partial edits to the documented KH2 party-parameter table.
///
/// The fixed 70-slot pointer table may alias character records. Patches are
/// applied in YAML order directly to those shared records, preserving all
/// pointers, aliases, omitted values, and unselected bytes exactly.
pub fn patch_party_params_table(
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
    validate_table(original)?;
    let patch: PartyParamsPatch = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidPartyParamsPatch(error.to_string()))?;
    if patch.0.is_empty() {
        return Err(ListPatchError::InvalidPartyParamsPatch(
            "at least one PRTY character edit is required".into(),
        ));
    }
    for entry in &patch.0 {
        cancelled(cancel)?;
        entry.patch.validate(&entry.character)?;
        if pointer_at(original, entry.pointer_slot)? == 0 {
            return Err(ListPatchError::InvalidPartyParamsPatch(format!(
                "{} is unavailable in this party-parameter table",
                entry.character
            )));
        }
    }

    let mut output = original.to_vec();
    for entry in patch.0 {
        cancelled(cancel)?;
        let pointer = pointer_at(original, entry.pointer_slot)?;
        entry.patch.apply(&mut output, pointer);
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + WORD_BYTES].copy_from_slice(&value.to_le_bytes());
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES + 2 * ENTRY_BYTES];
        write_u32(&mut bytes, 0, POINTER_COUNT as u32);
        for slot in 1..=34 {
            let pointer = if slot <= 2 {
                HEADER_BYTES
            } else {
                HEADER_BYTES + ENTRY_BYTES
            };
            write_u32(&mut bytes, WORD_BYTES + slot * WORD_BYTES, pointer as u32);
        }
        for record in 0..2 {
            for field in 0..ENTRY_FLOATS {
                let offset = HEADER_BYTES + record * ENTRY_BYTES + field * WORD_BYTES;
                bytes[offset..offset + WORD_BYTES]
                    .copy_from_slice(&((record * 100 + field) as f32 + 0.5).to_le_bytes());
            }
        }
        bytes
    }

    fn read_float(bytes: &[u8], offset: usize) -> f32 {
        f32::from_le_bytes(bytes[offset..offset + WORD_BYTES].try_into().unwrap())
    }

    #[test]
    fn patches_partial_records_and_preserves_pointer_aliases() {
        let original = fixture();
        let output = patch_party_params_table(
            &original,
            b"Sora:\n  WalkSpeed: 5.5\nValorForm:\n  RunSpeed: 6.5\nDonald:\n  JumpHeight: 7.5\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(&output[..HEADER_BYTES], &original[..HEADER_BYTES]);
        assert_eq!(read_float(&output, HEADER_BYTES), 5.5);
        assert_eq!(read_float(&output, HEADER_BYTES + WORD_BYTES), 6.5);
        assert_eq!(read_float(&output, HEADER_BYTES + 2 * WORD_BYTES), 2.5);
        assert_eq!(
            read_float(&output, HEADER_BYTES + ENTRY_BYTES + 2 * WORD_BYTES),
            7.5
        );
        assert_eq!(
            &output[HEADER_BYTES + ENTRY_BYTES + 3 * WORD_BYTES..],
            &original[HEADER_BYTES + ENTRY_BYTES + 3 * WORD_BYTES..]
        );
    }

    #[test]
    fn later_alias_edits_override_earlier_fields_in_source_order() {
        let output = patch_party_params_table(
            &fixture(),
            b"Sora:\n  WalkSpeed: 10\nValorForm:\n  WalkSpeed: 20\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(read_float(&output, HEADER_BYTES), 20.0);
    }

    #[test]
    fn rejects_malformed_tables_and_values() {
        let complete = fixture();
        for length in 0..HEADER_BYTES {
            assert!(matches!(
                patch_party_params_table(&complete[..length], b"Sora: { WalkSpeed: 1 }", &|| false),
                Err(ListPatchError::InvalidPartyParamsTable(_))
            ));
        }
        let mut wrong_count = fixture();
        write_u32(&mut wrong_count, 0, 69);
        let mut reserved = fixture();
        write_u32(&mut reserved, WORD_BYTES, HEADER_BYTES as u32);
        let mut inside_header = fixture();
        write_u32(&mut inside_header, WORD_BYTES * 2, 4);
        let mut gap = fixture();
        write_u32(
            &mut gap,
            WORD_BYTES * 3,
            (HEADER_BYTES + ENTRY_BYTES + WORD_BYTES) as u32,
        );
        let mut trailing = fixture();
        trailing.push(0);
        let mut non_finite = fixture();
        non_finite[HEADER_BYTES..HEADER_BYTES + WORD_BYTES]
            .copy_from_slice(&f32::NAN.to_le_bytes());
        for invalid in [
            &wrong_count,
            &reserved,
            &inside_header,
            &gap,
            &trailing,
            &non_finite,
        ] {
            assert!(matches!(
                patch_party_params_table(invalid, b"Sora: { WalkSpeed: 1 }", &|| false),
                Err(ListPatchError::InvalidPartyParamsTable(_))
            ));
        }
    }

    #[test]
    fn rejects_unknown_duplicate_empty_and_non_finite_edits() {
        for yaml in [
            "{}",
            "Unknown: { WalkSpeed: 1 }",
            "Sora: {}",
            "Sora: { Unknown: 1 }",
            "Sora: { WalkSpeed: .nan }",
            "Sora: { WalkSpeed: 1 }\nSora: { RunSpeed: 2 }",
        ] {
            assert!(
                matches!(
                    patch_party_params_table(&fixture(), yaml.as_bytes(), &|| false),
                    Err(ListPatchError::InvalidPartyParamsPatch(_))
                ),
                "{yaml}"
            );
        }
        let mut unavailable = fixture();
        write_u32(&mut unavailable, WORD_BYTES * 2, 0);
        assert!(matches!(
            patch_party_params_table(&unavailable, b"Sora: { WalkSpeed: 1 }", &|| false),
            Err(ListPatchError::InvalidPartyParamsPatch(_))
        ));
    }

    #[test]
    fn enforces_bounds_and_cancellation_without_mutating_input() {
        let original = fixture();
        let snapshot = original.clone();
        assert_eq!(
            patch_party_params_table(&vec![0; MAX_TABLE_BYTES + 1], b"{}", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_party_params_table(&original, &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        assert_eq!(
            patch_party_params_table(&original, b"Sora: { WalkSpeed: 1 }", &|| true),
            Err(ListPatchError::Cancelled)
        );
        let calls = Cell::new(0_u8);
        let result = patch_party_params_table(
            &original,
            b"Sora: { WalkSpeed: 1 }\nDonald: { RunSpeed: 2 }",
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
