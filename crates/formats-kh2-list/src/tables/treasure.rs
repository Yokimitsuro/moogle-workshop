//! What the chests and events give.

use serde::Deserialize;

use crate::bytes::{put, read_u16, write_u16};
use crate::error::ListPatchError;
use crate::patch::{UniqueMap, check_sizes, read_yaml};
use crate::records::{RecordEdit, edit_records, fields};

const HEADER_BYTES: usize = 4;
const ENTRY_BYTES: usize = 12;

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum TreasureTypePatch {
    Number(u8),
    Name(String),
}

impl TreasureTypePatch {
    fn value(&self) -> Result<u8, String> {
        match self {
            Self::Number(value) => Ok(*value),
            Self::Name(value) if value.eq_ignore_ascii_case("chest") => Ok(0),
            Self::Name(value) if value.eq_ignore_ascii_case("event") => Ok(1),
            Self::Name(value) => Err(format!("unknown treasure type {value}")),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct TreasureEdit {
    #[serde(rename = "Id")]
    id: Option<u16>,
    item_id: Option<u16>,
    #[serde(rename = "Type")]
    treasure_type: Option<TreasureTypePatch>,
    #[serde(alias = "World")]
    world_id: Option<u8>,
    #[serde(alias = "Room")]
    room_index: Option<u8>,
    room_chest_index: Option<u8>,
    event_id: Option<i16>,
    overall_chest_index: Option<i16>,
}

fields!(TreasureEdit {
    item_id: 2,
    world_id: 5,
    room_index: 6,
    room_chest_index: 7,
    event_id: 8,
    overall_chest_index: 10,
});

/// The changes of one treasure, with the key that it has in the patch.
struct Treasure(u16, TreasureEdit);

impl Treasure {
    fn kind(&self) -> Result<Option<u8>, String> {
        let kind = self.1.treasure_type.as_ref();
        kind.map(TreasureTypePatch::value).transpose()
    }
}

impl RecordEdit for Treasure {
    type Key = u16;

    const NAME: &'static str = "treasure";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidPatch;

    fn key(&self) -> Self::Key {
        self.0
    }

    fn read_key(record: &[u8]) -> Self::Key {
        read_u16(record, 0)
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        write_u16(record, 0, key);
    }

    fn check(&self) -> Result<(), String> {
        if self.1.id.is_some_and(|declared| declared != self.0) {
            return Err("it does not match its Id field".into());
        }
        self.kind().map(drop)
    }

    fn changes_record(&self) -> bool {
        self.1.declares_any() || self.1.treasure_type.is_some()
    }

    fn is_complete(&self) -> bool {
        // It must repeat its key, so that a mistake in the key does not add a treasure.
        self.1.id == Some(self.0)
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.1.write_fields(record);
        put(record, 4, self.kind()?);
        Ok(())
    }
}

/// Changes the treasures. A new one must have an `Id` field with the same number as its key.
///
/// The type of this file and its number of records are of 16 bits.
pub fn patch_treasure_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    check_sizes(original, patch_yaml, cancel)?;
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidTable("truncated header"));
    }
    if read_u16(original, 0) != 3 {
        return Err(ListPatchError::InvalidTable("unexpected file type"));
    }
    let patch: UniqueMap<u16, TreasureEdit> = read_yaml(patch_yaml, ListPatchError::InvalidPatch)?;
    let edits = patch.0.into_iter().map(|(id, edit)| Treasure(id, edit));
    let count = read_u16(original, 2).into();
    let records = edit_records(&original[HEADER_BYTES..], count, edits.collect(), cancel)?;
    let count = u16::try_from(records.len() / ENTRY_BYTES);
    let mut output = original[..HEADER_BYTES].to_vec();
    write_u16(
        &mut output,
        2,
        count.map_err(|_| ListPatchError::TableTooLarge)?,
    );
    output.extend(records);
    Ok(output)
}
