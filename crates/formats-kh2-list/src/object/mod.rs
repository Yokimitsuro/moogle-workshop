//! The objects of the game: characters, enemies, weapons, chests…

mod names;

use names::{ObjectForm, ObjectShadowSize, ObjectTargetType, ObjectType};
use serde::Deserialize;

use crate::bytes::{put, put_file_name, read_u16, read_u32, set_flag, write_u16, write_u32};
use crate::error::ListPatchError;
use crate::patch::{UniqueMap, check_sizes, read_yaml};
use crate::records::{HEADER_BYTES, RecordEdit, edit_records, fields};

const ENTRY_BYTES: usize = 96;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ObjectEntryEdit {
    object_id: Option<u32>,
    object_type: Option<ObjectType>,
    object_subtype: Option<u8>,
    draw_priority: Option<u8>,
    weapon_joint: Option<u8>,
    model_name: Option<String>,
    animation_name: Option<String>,
    flags: Option<u16>,
    object_target_type: Option<ObjectTargetType>,
    neo_status: Option<u16>,
    neo_moveset: Option<u16>,
    weight: Option<f32>,
    spawn_limiter: Option<u8>,
    page: Option<u8>,
    object_shadow_size: Option<ObjectShadowSize>,
    object_form: Option<ObjectForm>,
    no_apdx: Option<bool>,
    scissoring: Option<bool>,
}

fields!(ObjectEntryEdit {
    object_subtype: 5,
    draw_priority: 6,
    weapon_joint: 7,
    neo_status: 76,
    neo_moveset: 78,
    weight: 80,
    spawn_limiter: 84,
    page: 85,
});

/// The changes of one object, with the key that it has in the patch.
struct ObjectEdit(u32, ObjectEntryEdit);

impl ObjectEdit {
    /// Values written with a name, and their positions.
    fn named_values(&self) -> [(usize, Option<u8>); 4] {
        let edit = &self.1;
        [
            (4, edit.object_type.map(ObjectType::value)),
            (74, edit.object_target_type.map(ObjectTargetType::value)),
            (86, edit.object_shadow_size.map(ObjectShadowSize::value)),
            (87, edit.object_form.map(ObjectForm::value)),
        ]
    }

    fn names(&self) -> [(usize, Option<&str>); 2] {
        [
            (8, self.1.model_name.as_deref()),
            (40, self.1.animation_name.as_deref()),
        ]
    }
}

impl RecordEdit for ObjectEdit {
    type Key = u32;

    const NAME: &'static str = "object-entry";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidObjectTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidObjectPatch;

    fn key(&self) -> Self::Key {
        self.0
    }

    fn read_key(record: &[u8]) -> Self::Key {
        read_u32(record, 0)
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        write_u32(record, 0, key);
    }

    fn check(&self) -> Result<(), String> {
        if self.1.object_id.is_some_and(|declared| declared != self.0) {
            return Err("it does not match its ObjectId field".into());
        }
        if self.1.weight.is_some_and(|value| !value.is_finite()) {
            return Err("it has a non-finite weight".into());
        }
        let is_valid = |name: &str| {
            name.len() < 32
                && name
                    .bytes()
                    .all(|byte| byte == b' ' || byte.is_ascii_graphic())
        };
        if !self
            .names()
            .into_iter()
            .filter_map(|(_, name)| name)
            .all(is_valid)
        {
            return Err("it contains an invalid fixed name".into());
        }
        Ok(())
    }

    fn changes_record(&self) -> bool {
        let edit = &self.1;
        edit.declares_any()
            || self.named_values().iter().any(|(_, value)| value.is_some())
            || self.names().iter().any(|(_, name)| name.is_some())
            || edit.flags.is_some()
            || edit.no_apdx.is_some()
            || edit.scissoring.is_some()
    }

    fn is_complete(&self) -> bool {
        true
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        let edit = &self.1;
        edit.write_fields(record);
        for (offset, value) in self.named_values() {
            put(record, offset, value);
        }
        for (offset, name) in self.names() {
            put_file_name(record, offset, name);
        }
        let mut flags = edit.flags.unwrap_or_else(|| read_u16(record, 72));
        set_flag(&mut flags, 1 << 0, edit.no_apdx);
        set_flag(&mut flags, 1 << 4, edit.scissoring);
        write_u16(record, 72, flags);
        Ok(())
    }
}

/// Changes the objects. What a new object does not declare is zero.
///
/// The file fills its last 16 bytes with some data of its own, which goes back to the end.
pub fn patch_object_entry_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    check_sizes(original, patch_yaml, cancel)?;
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidObjectTable("truncated header"));
    }
    if read_u32(original, 0) != 3 {
        return Err(ListPatchError::InvalidObjectTable(
            "unexpected file version",
        ));
    }
    let count = read_u32(original, 4) as usize;
    let end = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidObjectTable("length overflow"))?;
    if original.len() != end.next_multiple_of(16) {
        return Err(ListPatchError::InvalidObjectTableLength {
            count,
            expected: end.next_multiple_of(16),
            actual: original.len(),
        });
    }
    let patch: UniqueMap<u32, ObjectEntryEdit> =
        read_yaml(patch_yaml, ListPatchError::InvalidObjectPatch)?;
    let edits = patch.0.into_iter().map(|(id, edit)| ObjectEdit(id, edit));
    let records = edit_records(&original[HEADER_BYTES..end], count, edits.collect(), cancel)?;
    let mut output = original[..HEADER_BYTES].to_vec();
    write_u32(&mut output, 4, (records.len() / ENTRY_BYTES) as u32);
    output.extend(records);
    output.extend(&original[end..]);
    Ok(output)
}
