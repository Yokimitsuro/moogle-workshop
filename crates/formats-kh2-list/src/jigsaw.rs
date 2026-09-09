use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const HEADER_BYTES: usize = 8;
const VERSION: u32 = 2;
const ENTRY_BYTES: usize = 10;

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum NamedByte {
    Number(u8),
    Name(String),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct JigsawEdit {
    picture: NamedByte,
    part: u8,
    #[serde(default)]
    text: u16,
    #[serde(default)]
    world: Option<NamedByte>,
    #[serde(default)]
    room: u8,
    #[serde(default)]
    jigsaw_id_world: u8,
    #[serde(default)]
    unk07: u8,
    #[serde(default)]
    unk08: u16,
}

fn normalized_name(name: &str) -> String {
    name.chars()
        .filter(|character| !character.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn picture_value(value: &NamedByte) -> Result<u8, ListPatchError> {
    let value = match value {
        NamedByte::Number(value) => *value,
        NamedByte::Name(name) => match normalized_name(name).as_str() {
            "awakening" => 0,
            "heart" => 1,
            "duality" => 2,
            "frontier" => 3,
            "daylight" => 4,
            "sunset" => 5,
            _ => {
                return Err(ListPatchError::InvalidJigsawPatch(format!(
                    "unknown picture {name}"
                )));
            }
        },
    };
    if value > 5 {
        return Err(ListPatchError::InvalidJigsawPatch(format!(
            "picture {value} is outside the documented range"
        )));
    }
    Ok(value)
}

fn world_value(value: Option<&NamedByte>) -> Result<u8, ListPatchError> {
    let Some(value) = value else {
        return Ok(0);
    };
    let value = match value {
        NamedByte::Number(value) => *value,
        NamedByte::Name(name) => match normalized_name(name).as_str() {
            "zz" | "worldzz" => 0,
            "endofsea" => 1,
            "twilighttown" => 2,
            "destinyisland" => 3,
            "hollowbastion" => 4,
            "beastscastle" => 5,
            "olympuscoliseum" => 6,
            "agrabah" => 7,
            "thelandofdragons" => 8,
            "hundredacrewood" | "100acrewood" => 9,
            "prideland" => 10,
            "atlantica" => 11,
            "disneycastle" => 12,
            "timelessriver" => 13,
            "halloweentown" => 14,
            "worldmap" => 15,
            "portroyal" => 16,
            "spaceparanoids" => 17,
            "theworldthatneverwas" => 18,
            _ => {
                return Err(ListPatchError::InvalidJigsawPatch(format!(
                    "unknown world {name}"
                )));
            }
        },
    };
    if value > 18 {
        return Err(ListPatchError::InvalidJigsawPatch(format!(
            "world {value} is outside the documented range"
        )));
    }
    Ok(value)
}

fn checked_length(count: usize) -> Option<usize> {
    count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
}

/// Applies complete puzzle-piece records to the documented KH2 jigsaw table.
///
/// Records are selected by their `(Picture, Part)` identity. Existing records
/// keep their position, new identities append in declarative order, and the
/// borrowed input is never modified.
pub fn patch_jigsaw_table(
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
        return Err(ListPatchError::InvalidJigsawTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != VERSION {
        return Err(ListPatchError::InvalidJigsawTable(
            "unexpected file version",
        ));
    }
    let count = usize::try_from(u32::from_le_bytes(
        original[4..8].try_into().expect("fixed header"),
    ))
    .map_err(|_| ListPatchError::InvalidJigsawTable("entry count cannot be represented"))?;
    if checked_length(count) != Some(original.len()) {
        return Err(ListPatchError::InvalidJigsawTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<JigsawEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidJigsawPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidJigsawPatch(
            "at least one jigsaw edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidJigsawPatch(
            "too many jigsaw edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let key = (original[offset], original[offset + 1]);
        if offsets.insert(key, offset).is_some() {
            return Err(ListPatchError::InvalidJigsawTable(
                "duplicate picture and part identity",
            ));
        }
    }

    let mut keys = BTreeSet::new();
    let mut validated = Vec::with_capacity(edits.len());
    let mut additions = 0_usize;
    for edit in edits {
        cancelled(cancel)?;
        let picture = picture_value(&edit.picture)?;
        let world = world_value(edit.world.as_ref())?;
        let key = (picture, edit.part);
        if !keys.insert(key) {
            return Err(ListPatchError::InvalidJigsawPatch(format!(
                "duplicate picture {} part {}",
                picture, edit.part
            )));
        }
        if !offsets.contains_key(&key) {
            additions = additions
                .checked_add(1)
                .ok_or(ListPatchError::TableTooLarge)?;
        }
        validated.push((edit, picture, world));
    }

    let output_count = count
        .checked_add(additions)
        .ok_or(ListPatchError::TableTooLarge)?;
    let output_len = checked_length(output_count).ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES || output_count > u32::MAX as usize {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = original.to_vec();
    output.resize(output_len, 0);
    let mut next_offset = original.len();
    for (edit, picture, world) in validated {
        cancelled(cancel)?;
        let key = (picture, edit.part);
        let offset = offsets.get(&key).copied().unwrap_or_else(|| {
            let offset = next_offset;
            next_offset += ENTRY_BYTES;
            offset
        });
        output[offset] = picture;
        output[offset + 1] = edit.part;
        write_u16(&mut output, offset + 2, edit.text);
        output[offset + 4] = world;
        output[offset + 5] = edit.room;
        output[offset + 6] = edit.jigsaw_id_world;
        output[offset + 7] = edit.unk07;
        write_u16(&mut output, offset + 8, edit.unk08);
    }
    write_u32(&mut output, 4, output_count as u32);
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES + ENTRY_BYTES * 2];
        write_u32(&mut bytes, 0, VERSION);
        write_u32(&mut bytes, 4, 2);
        bytes[8..18].copy_from_slice(&[2, 4, 0xdc, 0x05, 7, 1, 9, 10, 0x34, 0x12]);
        bytes[18..28].copy_from_slice(&[3, 5, 0x40, 0x06, 8, 2, 11, 12, 0x78, 0x56]);
        bytes
    }

    #[test]
    fn replaces_existing_identity_and_accepts_documented_names() {
        let original = fixture();
        let output = patch_jigsaw_table(
            &original,
            b"- Picture: Duality\n  Part: 4\n  Text: 1700\n  World: Agrabah\n  Room: 3\n  JigsawIdWorld: 13\n  Unk07: 14\n  Unk08: 4660\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(output.len(), original.len());
        assert_eq!(
            &output[8..18],
            &[2, 4, 0xa4, 0x06, 7, 3, 13, 14, 0x34, 0x12]
        );
        assert_eq!(&output[18..], &original[18..]);
    }

    #[test]
    fn appends_new_records_in_source_order_with_legacy_defaults() {
        let original = fixture();
        let output = patch_jigsaw_table(
            &original,
            b"- Picture: Heart\n  Part: 1\n  Text: 100\n- Picture: 0\n  Part: 2\n  World: The World That Never Was\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        assert_eq!(&output[28..38], &[1, 1, 100, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&output[38..48], &[0, 2, 0, 0, 18, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn rejects_invalid_layouts_identities_and_values() {
        let original = fixture();
        let mut wrong_version = original.clone();
        write_u32(&mut wrong_version, 0, 1);
        let mut duplicate_base = original.clone();
        let duplicate_identity = [duplicate_base[8], duplicate_base[9]];
        duplicate_base[18..20].copy_from_slice(&duplicate_identity);
        for invalid in [&original[..7], &wrong_version, &duplicate_base] {
            assert!(matches!(
                patch_jigsaw_table(invalid, b"- Picture: Heart\n  Part: 1\n", &|| false),
                Err(ListPatchError::InvalidJigsawTable(_))
            ));
        }
        for yaml in [
            "[]",
            "- Picture: Unknown\n  Part: 1\n",
            "- Picture: 6\n  Part: 1\n",
            "- Picture: Heart\n  Part: 1\n  World: 19\n",
            "- Picture: Heart\n  Part: 1\n  Unknown: 2\n",
            "- Picture: Heart\n  Part: 1\n- Picture: 1\n  Part: 1\n",
        ] {
            assert!(
                matches!(
                    patch_jigsaw_table(&original, yaml.as_bytes(), &|| false),
                    Err(ListPatchError::InvalidJigsawPatch(_))
                ),
                "{yaml}"
            );
        }
    }

    #[test]
    fn enforces_bounds_and_cancellation_without_mutating_input() {
        let original = fixture();
        let snapshot = original.clone();
        assert_eq!(
            patch_jigsaw_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_jigsaw_table(&original, &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        assert_eq!(
            patch_jigsaw_table(&original, b"- Picture: Heart\n  Part: 1\n", &|| true),
            Err(ListPatchError::Cancelled)
        );
        let calls = Cell::new(0_u8);
        let result = patch_jigsaw_table(
            &original,
            b"- Picture: Heart\n  Part: 1\n- Picture: Awakening\n  Part: 2\n",
            &|| {
                let next = calls.get() + 1;
                calls.set(next);
                next >= 5
            },
        );
        assert_eq!(result, Err(ListPatchError::Cancelled));
        assert_eq!(original, snapshot);
    }
}
