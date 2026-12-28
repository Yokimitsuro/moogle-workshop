//! The commands of a program.

use crate::error::{AreaScriptError, source_error};
use crate::text::{fixed_ascii, parse_i16, parse_i32, require};

/// What follows the name of a command. Its text appears in the errors.
enum Field {
    Number(&'static str),
    /// Up to four letters.
    Name(&'static str),
    /// Up to 32 letters.
    Text(&'static str),
}
use Field::{Name, Number, Text};

/// Code, how to write it and its fields.
type Command = (u16, &'static str, &'static [Field]);

const COMMANDS: &[Command] = &[
    (0x00, "Spawn \"<name>\"", &[Name("spawn name")]),
    (
        0x01,
        "MapVisibility <flags-1> <flags-2>",
        &[Number("map-visibility flag"), Number("map-visibility flag")],
    ),
    (
        0x03,
        "CasualSpawn <chance> \"<name>\"",
        &[Number("casual-spawn chance"), Name("casual spawn name")],
    ),
    (0x04, "Capacity <value>", &[Number("capacity")]),
    (0x05, "AllocEnemy <value>", &[Number("enemy allocation")]),
    (
        0x06,
        "EnemyHistoryDepth <value>",
        &[Number("enemy history depth")],
    ),
    (
        0x07,
        "GimmickHistoryDepth <value>",
        &[Number("gimmick history depth")],
    ),
    (0x09, "SpawnAlt \"<name>\"", &[Name("alternate spawn name")]),
    (0x0a, "MapScript <id>", &[Number("map script")]),
    (
        0x0b,
        "BarrierFlag <value-1> <value-2>",
        &[Number("barrier flag"), Number("barrier flag")],
    ),
    (0x0e, "NaviMap <value>", &[Number("navigation map")]),
    (0x11, "MsgWall <message-id>", &[Number("wall message id")]),
    (0x12, "AllocPacket <value>", &[Number("packet allocation")]),
    (0x13, "Camera <mode>", &[Number("camera mode")]),
    (0x14, "StatusFlag3", &[]),
    (
        0x15,
        "Mission <id> \"<name>\"",
        &[Number("mission id"), Text("mission name")],
    ),
    (0x16, "Bar \"<path>\"", &[Text("layout")]),
    (0x17, "StatusFlag5", &[]),
    (
        0x18,
        "AllocEffect <value-1> <value-2>",
        &[Number("effect allocation"), Number("effect allocation")],
    ),
    (0x19, "Progress <flag>", &[Number("progress flag")]),
    (
        0x1a,
        "VisibilityOn <value>",
        &[Number("visibility-on value")],
    ),
    (
        0x1b,
        "VisibilityOff <value>",
        &[Number("visibility-off value")],
    ),
    (0x1d, "Recov <value>", &[Number("recovery value")]),
    (0x1e, "BattleLevel <value>", &[Number("battle level")]),
    (0x1f, "Gacha \"<name>\"", &[Name("gacha name")]),
];

const PARTIES: [&str; 7] = [
    "NO_FRIEND",
    "DEFAULT",
    "W_FRIEND",
    "W_FRIEND_IN",
    "W_FRIEND_FIX",
    "W_FRIEND_ONLY",
    "DONALD_ONLY",
];

/// Some commands had another name before their use was known.
fn current_name(name: &str) -> &str {
    match name {
        "Layout" => "Bar",
        "Unk06" => "EnemyHistoryDepth",
        "Unk07" => "GimmickHistoryDepth",
        "Unk0e" => "NaviMap",
        "Unk1d" => "Recov",
        "Unk1f" => "Gacha",
        name => name,
    }
}

/// Adds a command to a program.
pub(crate) fn compile(
    output: &mut Vec<u8>,
    tokens: &[String],
    line: usize,
) -> Result<(), AreaScriptError> {
    let Some((name, values)) = tokens.split_first() else {
        return Ok(());
    };
    let mut payload = Vec::new();
    let code = match name.as_str() {
        "Party" => {
            require(tokens, 2, line, "Party <party-layout>")?;
            let party = PARTIES.iter().position(|party| party == &values[0]);
            let party = party.ok_or_else(|| source_error(line, "unknown Party layout"))?;
            payload.extend_from_slice(&(party as u32).to_le_bytes());
            0x0f
        }
        "Bgm" => {
            require(tokens, 3, line, "Bgm <primary|Default> <secondary|Default>")?;
            for (value, field) in values.iter().zip(["primary BGM", "secondary BGM"]) {
                let music = match value.as_str() {
                    "Default" => 0,
                    value => parse_i16(value, line, field)?,
                };
                payload.extend_from_slice(&music.to_le_bytes());
            }
            0x10
        }
        "RandomSpawn" => {
            if values.is_empty() {
                return Err(source_error(
                    line,
                    "expected RandomSpawn \"<name>\" [\"<name>\" ...]",
                ));
            }
            for name in values {
                payload.extend(fixed_ascii(name, 4, line, "random spawn name", true)?);
            }
            0x02
        }
        name => {
            let name = current_name(name);
            let command = COMMANDS
                .iter()
                .find(|(_, usage, _)| usage.split(' ').next() == Some(name));
            let (code, usage, fields) = command.ok_or_else(|| {
                source_error(line, format!("unsupported top-level command '{name}'"))
            })?;
            require(tokens, fields.len() + 1, line, usage)?;
            for (field, value) in fields.iter().zip(values) {
                payload.extend(match field {
                    Number(field) => parse_i32(value, line, field)?.to_le_bytes().to_vec(),
                    Name(field) => fixed_ascii(value, 4, line, field, true)?,
                    Text(field) => fixed_ascii(value, 32, line, field, false)?,
                });
            }
            *code
        }
    };
    write(output, code, &payload, line)
}

/// Writes the code of a command, its length in groups of four bytes and its values.
pub(crate) fn write(
    output: &mut Vec<u8>,
    code: u16,
    payload: &[u8],
    line: usize,
) -> Result<(), AreaScriptError> {
    if !payload.len().is_multiple_of(4) {
        return Err(source_error(line, "internal command alignment error"));
    }
    let words = u16::try_from(payload.len() / 4)
        .map_err(|_| source_error(line, "command payload is too large"))?;
    output.extend_from_slice(&code.to_le_bytes());
    output.extend_from_slice(&words.to_le_bytes());
    output.extend_from_slice(payload);
    Ok(())
}
