use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use serde_yaml_ng::Value;
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 48;

#[derive(Debug, Clone, Copy)]
struct CommandFlags(u32);

impl<'de> Deserialize<'de> for CommandFlags {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        parse_flags(&value)
            .map(Self)
            .map_err(serde::de::Error::custom)
    }
}

fn parse_flag_name(value: &str) -> Option<u32> {
    let normalized = value
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .map(|byte| byte.to_ascii_lowercase())
        .collect::<Vec<_>>();
    Some(match normalized.as_slice() {
        b"cursor" => 0x0000_0001,
        b"land" => 0x0000_0002,
        b"force" => 0x0000_0004,
        b"combo" => 0x0000_0008,
        b"battle" => 0x0000_0010,
        b"secure" => 0x0000_0020,
        b"require" => 0x0000_0040,
        b"nocombo" | b"nocombos" | b"nocombocommand" | b"nocombomenu" | b"nocombomenucommand" => {
            0x0000_0080
        }
        b"drive" => 0x0000_0100,
        b"short" => 0x0000_0200,
        b"disablesora" => 0x0000_0400,
        b"disableroxas" => 0x0000_0800,
        b"disablelionsora" | b"disablelionkingsora" => 0x0000_1000,
        b"disablelimitform" => 0x0000_2000,
        b"unused" => 0x0000_4000,
        b"disableskateboard" => 0x0000_8000,
        b"inbattleonly" | b"battlemodeonly" => 0x0001_0000,
        _ => return None,
    })
}

fn parse_flags(value: &Value) -> Result<u32, String> {
    match value {
        Value::Number(number) => number
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| "Flags must fit in an unsigned 32-bit value".into()),
        Value::String(names) => names
            .split([',', '|'])
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .try_fold(0_u32, |flags, name| {
                parse_flag_name(name)
                    .map(|flag| flags | flag)
                    .ok_or_else(|| format!("unknown command flag '{name}'"))
            }),
        Value::Sequence(names) => names.iter().try_fold(0_u32, |flags, name| {
            let name = name
                .as_str()
                .ok_or_else(|| "Flags entries must be names".to_owned())?;
            parse_flag_name(name)
                .map(|flag| flags | flag)
                .ok_or_else(|| format!("unknown command flag '{name}'"))
        }),
        _ => Err("Flags must be an integer, a comma-separated string, or a list of names".into()),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct CommandEdit {
    id: u16,
    #[serde(default)]
    execute: Option<u16>,
    #[serde(default)]
    argument: Option<i16>,
    #[serde(default, rename = "SubMenu")]
    submenu: Option<i8>,
    #[serde(default)]
    cmd_icon: Option<u8>,
    #[serde(default)]
    message_id: Option<i32>,
    #[serde(default)]
    flags: Option<CommandFlags>,
    #[serde(default)]
    range: Option<f32>,
    #[serde(default)]
    dir: Option<f32>,
    #[serde(default)]
    dir_range: Option<f32>,
    #[serde(default)]
    cost: Option<u8>,
    #[serde(default)]
    cmd_camera: Option<u8>,
    #[serde(default)]
    priority: Option<u8>,
    #[serde(default)]
    cmd_receiver: Option<u8>,
    #[serde(default)]
    time: Option<u16>,
    #[serde(default)]
    require: Option<u16>,
    #[serde(default)]
    mark: Option<u8>,
    #[serde(default)]
    cmd_action: Option<u8>,
    #[serde(default)]
    reaction_count: Option<u16>,
    #[serde(default)]
    dist_range: Option<u16>,
    #[serde(default)]
    score: Option<u16>,
    #[serde(default)]
    disable_form: Option<u16>,
    #[serde(default)]
    group: Option<u8>,
    #[serde(default)]
    reserve: Option<u8>,
}

impl CommandEdit {
    fn changes_record(&self) -> bool {
        self.execute.is_some()
            || self.argument.is_some()
            || self.submenu.is_some()
            || self.cmd_icon.is_some()
            || self.message_id.is_some()
            || self.flags.is_some()
            || self.range.is_some()
            || self.dir.is_some()
            || self.dir_range.is_some()
            || self.cost.is_some()
            || self.cmd_camera.is_some()
            || self.priority.is_some()
            || self.cmd_receiver.is_some()
            || self.time.is_some()
            || self.require.is_some()
            || self.mark.is_some()
            || self.cmd_action.is_some()
            || self.reaction_count.is_some()
            || self.dist_range.is_some()
            || self.score.is_some()
            || self.disable_form.is_some()
            || self.group.is_some()
            || self.reserve.is_some()
    }
}

fn write_i16(bytes: &mut [u8], offset: usize, value: i16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}
fn write_i32(bytes: &mut [u8], offset: usize, value: i32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}
fn write_f32(bytes: &mut [u8], offset: usize, value: f32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Applies bounded, partial YAML edits to a documented KH2 command table.
/// Existing records retain their order and undeclared bytes. New IDs are
/// appended in source order with zero defaults.
pub fn patch_command_table(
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
        return Err(ListPatchError::InvalidCommandTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 2 {
        return Err(ListPatchError::InvalidCommandTable("unexpected file type"));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidCommandTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidCommandTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<CommandEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidCommandPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidCommandPatch(
            "at least one command edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidCommandPatch(
            "too many command edits".into(),
        ));
    }
    let mut patch_ids = BTreeSet::new();
    for edit in &edits {
        if !patch_ids.insert(edit.id) {
            return Err(ListPatchError::InvalidCommandPatch(format!(
                "duplicate command id {}",
                edit.id
            )));
        }
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidCommandPatch(format!(
                "command id {} does not change any field",
                edit.id
            )));
        }
        if [edit.range, edit.dir, edit.dir_range]
            .into_iter()
            .flatten()
            .any(|value| !value.is_finite())
        {
            return Err(ListPatchError::InvalidCommandPatch(format!(
                "command id {} contains a non-finite value",
                edit.id
            )));
        }
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let id = u16::from_le_bytes(original[offset..offset + 2].try_into().expect("record"));
        if offsets.insert(id, offset).is_some() {
            return Err(ListPatchError::InvalidCommandTable("duplicate command id"));
        }
    }
    let added = edits
        .iter()
        .filter(|edit| !offsets.contains_key(&edit.id))
        .count();
    let output_count = count
        .checked_add(added)
        .ok_or(ListPatchError::InvalidCommandTable("count overflow"))?;
    let output_len = output_count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES || output_count > u32::MAX as usize {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0; output_len];
    output[..original.len()].copy_from_slice(original);
    write_u32(&mut output, 4, output_count as u32);
    let mut next = original.len();
    for edit in &edits {
        if let Entry::Vacant(entry) = offsets.entry(edit.id) {
            write_u16(&mut output, next, edit.id);
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for edit in edits {
        cancelled(cancel)?;
        let offset = offsets[&edit.id];
        if let Some(value) = edit.execute {
            write_u16(&mut output, offset + 2, value);
        }
        if let Some(value) = edit.argument {
            write_i16(&mut output, offset + 4, value);
        }
        if let Some(value) = edit.submenu {
            output[offset + 6] = value as u8;
        }
        if let Some(value) = edit.cmd_icon {
            output[offset + 7] = value;
        }
        if let Some(value) = edit.message_id {
            write_i32(&mut output, offset + 8, value);
        }
        if let Some(value) = edit.flags {
            write_u32(&mut output, offset + 12, value.0);
        }
        if let Some(value) = edit.range {
            write_f32(&mut output, offset + 16, value);
        }
        if let Some(value) = edit.dir {
            write_f32(&mut output, offset + 20, value);
        }
        if let Some(value) = edit.dir_range {
            write_f32(&mut output, offset + 24, value);
        }
        if let Some(value) = edit.cost {
            output[offset + 28] = value;
        }
        if let Some(value) = edit.cmd_camera {
            output[offset + 29] = value;
        }
        if let Some(value) = edit.priority {
            output[offset + 30] = value;
        }
        if let Some(value) = edit.cmd_receiver {
            output[offset + 31] = value;
        }
        if let Some(value) = edit.time {
            write_u16(&mut output, offset + 32, value);
        }
        if let Some(value) = edit.require {
            write_u16(&mut output, offset + 34, value);
        }
        if let Some(value) = edit.mark {
            output[offset + 36] = value;
        }
        if let Some(value) = edit.cmd_action {
            output[offset + 37] = value;
        }
        if let Some(value) = edit.reaction_count {
            write_u16(&mut output, offset + 38, value);
        }
        if let Some(value) = edit.dist_range {
            write_u16(&mut output, offset + 40, value);
        }
        if let Some(value) = edit.score {
            write_u16(&mut output, offset + 42, value);
        }
        if let Some(value) = edit.disable_form {
            write_u16(&mut output, offset + 44, value);
        }
        if let Some(value) = edit.group {
            output[offset + 46] = value;
        }
        if let Some(value) = edit.reserve {
            output[offset + 47] = value;
        }
    }
    cancelled(cancel)?;
    Ok(output)
}
