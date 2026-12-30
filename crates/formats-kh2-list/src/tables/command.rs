//! The commands of the battle menu.

use serde::{Deserialize, Deserializer};
use serde_yaml_ng::Value;

use crate::bytes::{put, read_u16, write_u16};
use crate::error::ListPatchError;
use crate::names::named_values;
use crate::records::{RecordEdit, fields, patch_records};

const ENTRY_BYTES: usize = 48;

named_values! {
    icon: ["None|Null", "Attack", "Magic", "Item", "Form", "Summon", "Friend", "Limit"],
    camera: ["Null", "Watch", "LockOn", "WatchLockOn"],
    receiver: ["Player", "Target", "Both"],
    action: ["Null", "Idle", "Jump"],
}

#[derive(Debug, Clone, Copy)]
struct CommandFlags(u32);

impl<'de> Deserialize<'de> for CommandFlags {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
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
    execute: Option<u16>,
    argument: Option<i16>,
    #[serde(rename = "SubMenu")]
    submenu: Option<i8>,
    #[serde(default, deserialize_with = "icon")]
    cmd_icon: Option<u8>,
    message_id: Option<i32>,
    flags: Option<CommandFlags>,
    range: Option<f32>,
    dir: Option<f32>,
    dir_range: Option<f32>,
    cost: Option<u8>,
    #[serde(default, deserialize_with = "camera")]
    cmd_camera: Option<u8>,
    priority: Option<u8>,
    #[serde(default, deserialize_with = "receiver")]
    cmd_receiver: Option<u8>,
    time: Option<u16>,
    require: Option<u16>,
    mark: Option<u8>,
    #[serde(default, deserialize_with = "action")]
    cmd_action: Option<u8>,
    reaction_count: Option<u16>,
    dist_range: Option<u16>,
    score: Option<u16>,
    disable_form: Option<u16>,
    group: Option<u8>,
    reserve: Option<u8>,
}

fields!(CommandEdit {
    execute: 2,
    argument: 4,
    submenu: 6,
    cmd_icon: 7,
    message_id: 8,
    range: 16,
    dir: 20,
    dir_range: 24,
    cost: 28,
    cmd_camera: 29,
    priority: 30,
    cmd_receiver: 31,
    time: 32,
    require: 34,
    mark: 36,
    cmd_action: 37,
    reaction_count: 38,
    dist_range: 40,
    score: 42,
    disable_form: 44,
    group: 46,
    reserve: 47,
});

impl RecordEdit for CommandEdit {
    type Key = u16;

    const NAME: &'static str = "command";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const FILE_TYPE: u32 = 2;
    const KEEPS_ORDER: bool = true;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidCommandTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidCommandPatch;

    fn key(&self) -> Self::Key {
        self.id
    }

    fn read_key(record: &[u8]) -> Self::Key {
        read_u16(record, 0)
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        write_u16(record, 0, key);
    }

    fn check(&self) -> Result<(), String> {
        let decimals = [self.range, self.dir, self.dir_range];
        if decimals.into_iter().flatten().all(f32::is_finite) {
            Ok(())
        } else {
            Err("it contains a non-finite value".into())
        }
    }

    fn changes_record(&self) -> bool {
        self.declares_any() || self.flags.is_some()
    }

    fn is_complete(&self) -> bool {
        true
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        put(record, 12, self.flags.map(|flags| flags.0));
        Ok(())
    }
}

/// Changes the commands. Records are chosen by `Id`. What a new command does not declare
/// is zero.
pub fn patch_command_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<CommandEdit>(original, patch_yaml, cancel)
}
