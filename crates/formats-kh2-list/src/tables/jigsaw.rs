//! The pieces of the puzzles.

use serde::Deserialize;

use crate::bytes::write_u16;
use crate::error::ListPatchError;
use crate::patch::{check_sizes, read_yaml};
use crate::records::{RecordEdit, apply_edits};
use crate::worlds::world_number;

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

fn picture_value(value: &NamedByte) -> Result<u8, String> {
    let value = match value {
        NamedByte::Number(value) => *value,
        NamedByte::Name(name) => match name.to_lowercase().trim() {
            "awakening" => 0,
            "heart" => 1,
            "duality" => 2,
            "frontier" => 3,
            "daylight" => 4,
            "sunset" => 5,
            _ => {
                return Err(format!("unknown picture {name}"));
            }
        },
    };
    if value > 5 {
        return Err(format!("picture {value} is outside the documented range"));
    }
    Ok(value)
}

fn world_value(value: Option<&NamedByte>) -> Result<u8, String> {
    let value = match value {
        None => 0,
        Some(NamedByte::Number(value)) => *value,
        Some(NamedByte::Name(name)) => {
            world_number(name).ok_or_else(|| format!("unknown world {name}"))?
        }
    };
    if value > 18 {
        return Err(format!("world {value} is outside the documented range"));
    }
    Ok(value)
}

/// An edit with its names already changed to numbers.
struct Piece {
    picture: u8,
    world: u8,
    edit: JigsawEdit,
}

impl RecordEdit for Piece {
    type Key = (u8, u8);

    const NAME: &'static str = "jigsaw";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const FILE_TYPE: u32 = VERSION;
    const KEEPS_ORDER: bool = true;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidJigsawTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidJigsawPatch;

    fn key(&self) -> Self::Key {
        (self.picture, self.edit.part)
    }

    fn read_key(record: &[u8]) -> Self::Key {
        (record[0], record[1])
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        (record[0], record[1]) = key;
    }

    fn changes_record(&self) -> bool {
        true
    }

    fn is_complete(&self) -> bool {
        true
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        write_u16(record, 2, self.edit.text);
        record[4] = self.world;
        record[5] = self.edit.room;
        record[6] = self.edit.jigsaw_id_world;
        record[7] = self.edit.unk07;
        write_u16(record, 8, self.edit.unk08);
        Ok(())
    }
}

/// Replaces whole pieces, chosen by `Picture` and `Part`.
pub fn patch_jigsaw_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    check_sizes(original, patch_yaml, cancel)?;
    let edits: Vec<JigsawEdit> = read_yaml(patch_yaml, ListPatchError::InvalidJigsawPatch)?;
    let pieces = edits
        .into_iter()
        .map(|edit| {
            Ok(Piece {
                picture: picture_value(&edit.picture)?,
                world: world_value(edit.world.as_ref())?,
                edit,
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(ListPatchError::InvalidJigsawPatch)?;
    apply_edits(original, pieces, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::write_u32;
    use crate::limits::{MAX_PATCH_BYTES, MAX_TABLE_BYTES};
    use crate::records::HEADER_BYTES;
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
