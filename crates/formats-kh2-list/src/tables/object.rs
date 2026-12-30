//! The objects of the game: characters, enemies, weapons, chests…

use serde::Deserialize;

use crate::bytes::{put_file_name, read_u16, read_u32, set_flag, write_u16, write_u32};
use crate::error::ListPatchError;
use crate::names::named_values;
use crate::patch::{UniqueMap, check_sizes, read_yaml};
use crate::records::{HEADER_BYTES, RecordEdit, edit_records, fields};

const ENTRY_BYTES: usize = 96;

named_values! {
    object_type: [
        "PLAYER", "FRIEND", "NPC", "BOSS", "ZAKO", "WEAPON", "E_WEAPON", "SP", "F_OBJ", "BTLNPC",
        "TREASURE", "SUBMENU", "L_BOSS", "G_OBJ", "MEMO", "RTN", "MINIGAME", "WORLDMAP",
        "PRIZEBOX", "SUMMON", "SHOP", "L_ZAKO", "MASSEFFECT", "E_OBJ", "JIGSAW",
    ],
    target_type: ["M", "S", "L"],
    shadow_size: [
        "NoShadow", "SmallShadow", "MiddleShadow", "LargeShadow", "SmallMovingShadow",
        "MiddleMovingShadow", "LargeMovingShadow",
    ],
    // Which commands the character has.
    object_form: [
        "SoraRoxasDefault", "ValorForm", "WisdomForm", "LimitForm", "MasterForm", "FinalForm",
        "AntiForm", "LionSora", "AtlanticaSora", "CarpetSora", "RoxasDualWield", "Default",
        "CubeCardForm",
    ],
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ObjectEntryEdit {
    object_id: Option<u32>,
    #[serde(default, deserialize_with = "object_type")]
    object_type: Option<u8>,
    #[serde(alias = "SubType")]
    object_subtype: Option<u8>,
    draw_priority: Option<u8>,
    weapon_joint: Option<u8>,
    model_name: Option<String>,
    animation_name: Option<String>,
    #[serde(alias = "Flag")]
    flags: Option<u16>,
    #[serde(default, alias = "TargetType", deserialize_with = "target_type")]
    object_target_type: Option<u8>,
    padding: Option<u8>,
    neo_status: Option<u16>,
    neo_moveset: Option<u16>,
    weight: Option<f32>,
    spawn_limiter: Option<u8>,
    page: Option<u8>,
    #[serde(default, alias = "ShadowSize", deserialize_with = "shadow_size")]
    object_shadow_size: Option<u8>,
    #[serde(default, alias = "CommandMenuOption", deserialize_with = "object_form")]
    object_form: Option<u8>,
    spawn_object1: Option<u16>,
    spawn_object2: Option<u16>,
    spawn_object3: Option<u16>,
    spawn_object4: Option<u16>,
    no_apdx: Option<bool>,
    before: Option<bool>,
    fix_color: Option<bool>,
    fly: Option<bool>,
    scissoring: Option<bool>,
    is_pirate: Option<bool>,
    wall_occlusion: Option<bool>,
    hift: Option<bool>,
}

fields!(ObjectEntryEdit {
    object_type: 4,
    object_subtype: 5,
    draw_priority: 6,
    weapon_joint: 7,
    object_target_type: 74,
    padding: 75,
    neo_status: 76,
    neo_moveset: 78,
    weight: 80,
    spawn_limiter: 84,
    page: 85,
    object_shadow_size: 86,
    object_form: 87,
    spawn_object1: 88,
    spawn_object2: 90,
    spawn_object3: 92,
    spawn_object4: 94,
});

/// The changes of one object, with the key that it has in the patch.
struct ObjectEdit(u32, ObjectEntryEdit);

impl ObjectEdit {
    /// The options that share a number, from the first bit to the last one.
    fn options(&self) -> [Option<bool>; 8] {
        let edit = &self.1;
        [
            edit.no_apdx,
            edit.before,
            edit.fix_color,
            edit.fly,
            edit.scissoring,
            edit.is_pirate,
            edit.wall_occlusion,
            edit.hift,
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
            || self.names().iter().any(|(_, name)| name.is_some())
            || edit.flags.is_some()
            || self.options().iter().any(Option::is_some)
    }

    fn is_complete(&self) -> bool {
        true
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        let edit = &self.1;
        edit.write_fields(record);
        for (offset, name) in self.names() {
            put_file_name(record, offset, name);
        }
        let mut flags = edit.flags.unwrap_or_else(|| read_u16(record, 72));
        for (bit, option) in self.options().into_iter().enumerate() {
            set_flag(&mut flags, 1 << bit, option);
        }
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
