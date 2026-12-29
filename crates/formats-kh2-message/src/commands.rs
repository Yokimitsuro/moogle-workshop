//! Commands inside a text: colours, sizes, buttons…

use crate::MessageLanguage;
use crate::error::MessagePatchError;
use crate::list::command_length;

/// The icons in the order of the icon sheet of the game.
const ICONS: [&str; 60] = [
    "item-consumable",
    "item-tent",
    "item-key",
    "ability-unequip",
    "weapon-keyblade",
    "weapon-staff",
    "weapon-shield",
    "armor",
    "magic",
    "material",
    "exclamation-mark",
    "question-mark",
    "auto-equip",
    "ability-equip",
    "weapon-keyblade-equip",
    "weapon-staff-equip",
    "weapon-shield-equip",
    "accessory",
    "magic-nocharge",
    "party",
    "button-select",
    "button-start",
    "button-dpad",
    "tranquil",
    "remembrance",
    "form",
    "ai-mode-frequent",
    "ai-mode-moderate",
    "ai-mode-rare",
    "ai-settings",
    "button-r1",
    "button-r2",
    "button-l1",
    "button-l2",
    "button-triangle",
    "button-cross",
    "button-square",
    "button-circle",
    "gem-dark",
    "gem-blazing",
    "gem-frost",
    "gem-lightning",
    "gem-power",
    "gem-lucid",
    "gem-dense",
    "gem-twilight",
    "gem-mythril",
    "gem-bright",
    "gem-energy",
    "gem-serenity",
    "gem-orichalcum",
    "rank-s",
    "rank-a",
    "rank-b",
    "rank-c",
    "gumi-brush",
    "gumi-blueprint",
    "gumi-ship",
    "gumi-block",
    "gumi-gear",
];

/// The buttons, which change with the controller. The first one is number 218.
const FIRST_BUTTON: u8 = 218;
const BUTTONS: [&str; 32] = [
    "dynamic-cross",
    "dynamic-circle",
    "dynamic-circle-jp",
    "dynamic-cross-jp",
    "dynamic-square",
    "dynamic-triangle",
    "dynamic-l1",
    "dynamic-r1",
    "dynamic-l2",
    "dynamic-r2",
    "dynamic-l3",
    "dynamic-r3",
    "dynamic-select",
    "dynamic-start",
    "dynamic-left-analog",
    "dynamic-right-analog",
    "dynamic-analog",
    "dynamic-dpad",
    "dynamic-dpad-up-down",
    "dynamic-dpad-left-right",
    "dynamic-dpad-up",
    "dynamic-dpad-down",
    "dynamic-dpad-left",
    "dynamic-dpad-right",
    "dynamic-left-analog-up",
    "dynamic-left-analog-down",
    "dynamic-left-analog-left",
    "dynamic-left-analog-right",
    "dynamic-right-analog-up",
    "dynamic-right-analog-down",
    "dynamic-right-analog-left",
    "dynamic-right-analog-right",
];

/// Adds a command, without its braces.
pub(crate) fn encode_command(command: &str, output: &mut Vec<u8>) -> Result<(), MessagePatchError> {
    let command = command.trim();
    let (name, value) = command.split_once(' ').unwrap_or((command, ""));
    match name {
        ":reset" if command == name => output.push(0x03),
        ":clear" if command == name => output.push(0x10),
        _ if command == name && !name.starts_with(":unk") => return Err(unsupported(command)),
        ":scale" => output.extend([0x0a, parse_byte(value, "scale")?]),
        ":width" => output.extend([0x0b, parse_byte(value, "width")?]),
        ":color" => {
            let color =
                parse_color(value).ok_or_else(|| unsupported("color requires #RRGGBBAA"))?;
            output.push(0x07);
            output.extend(color);
        }
        ":position" => {
            let (x, y) = value
                .split_once(',')
                .ok_or_else(|| unsupported("position requires X,Y"))?;
            let x = x.trim().parse::<i16>();
            let y = y.trim().parse::<i16>();
            let x = x.map_err(|_| unsupported("position X must fit i16"))?;
            let y = y.map_err(|_| unsupported("position Y must fit i16"))?;
            output.push(0x11);
            output.extend(x.to_le_bytes());
            output.extend(y.to_le_bytes());
        }
        ":icon" => {
            let name = value.trim();
            let number = icon(name).ok_or_else(|| unsupported(&format!("unknown icon {name}")))?;
            output.extend([0x09, number]);
        }
        ":unk" => {
            let hex = value
                .strip_prefix("0x")
                .or_else(|| value.strip_prefix("0X"))
                .unwrap_or(value);
            let byte = u8::from_str_radix(hex, 16);
            output.push(byte.map_err(|_| unsupported("unk requires one hexadecimal byte"))?);
        }
        // How long each letter waits, in frames.
        ":chardelay" => push_values(0x15, value, command, output)?,
        // How long the text waits, in frames.
        ":delay" => push_values(0x14, value, command, output)?,
        ":delayandfade" => push_values(0x17, value, command, output)?,
        // One of the colours of the world.
        ":theme" => push_values(0x04, value, command, output)?,
        // Its name was forgotten, so nobody can know what it does.
        _ if name.strip_prefix(':').and_then(parse_hex).is_some() => {}
        _ => {
            // A command without a name: its number, and then its values.
            let number = name
                .strip_prefix(":unk")
                .and_then(parse_hex)
                .ok_or_else(|| unsupported(command))?;
            push_values(number, value, command, output)?;
        }
    }
    Ok(())
}

/// Adds a command and its values, which are written as `02 00 06`.
fn push_values(
    number: u8,
    values: &str,
    command: &str,
    output: &mut Vec<u8>,
) -> Result<(), MessagePatchError> {
    let values = values
        .split_whitespace()
        .map(parse_hex)
        .collect::<Option<Vec<_>>>()
        .filter(|values| values.len() + 1 == command_length(number, MessageLanguage::English))
        .ok_or_else(|| unsupported(command))?;
    output.push(number);
    output.extend(values);
    Ok(())
}

fn icon(name: &str) -> Option<u8> {
    let find = |names: &[&str]| names.iter().position(|icon| *icon == name);
    let button = || find(&BUTTONS).map(|place| FIRST_BUTTON + place as u8);
    find(&ICONS).map(|place| place as u8).or_else(button)
}

fn parse_hex(value: &str) -> Option<u8> {
    let is_byte = value.len() == 2 && value.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_byte
        .then(|| u8::from_str_radix(value, 16).ok())
        .flatten()
}

fn unsupported(message: &str) -> MessagePatchError {
    MessagePatchError::UnsupportedText(message.into())
}

fn parse_byte(value: &str, label: &str) -> Result<u8, MessagePatchError> {
    value.trim().parse::<u8>().map_err(|_| {
        MessagePatchError::UnsupportedText(format!("{label} requires an integer from 0 to 255"))
    })
}

fn parse_color(value: &str) -> Option<[u8; 4]> {
    let value = value.strip_prefix('#').unwrap_or(value);
    if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(u32::from_str_radix(value, 16).ok()?.to_be_bytes())
}
