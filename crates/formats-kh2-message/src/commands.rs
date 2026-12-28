//! Commands inside a text: colours, sizes, buttons…

use crate::error::MessagePatchError;

/// The buttons, which change with the controller. The first one is number 218.
const FIRST_ICON: u8 = 218;
const ICONS: [&str; 32] = [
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
        _ if command == name => return Err(unsupported(command)),
        ":scale" => output.extend([0x0a, parse_byte(value, "scale")?]),
        ":width" => output.extend([0x0b, parse_byte(value, "width")?]),
        ":color" if value.starts_with('#') => {
            let [red, green, blue, alpha] =
                parse_color(value).ok_or_else(|| unsupported("color requires #RRGGBBAA"))?;
            output.extend([0x07, blue, green, red, alpha]);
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
            let icon = ICONS.iter().position(|icon| *icon == name);
            let icon = icon.ok_or_else(|| unsupported(&format!("unknown dynamic icon {name}")))?;
            output.extend([0x09, FIRST_ICON + icon as u8]);
        }
        ":unk" => {
            let hex = value
                .strip_prefix("0x")
                .or_else(|| value.strip_prefix("0X"))
                .unwrap_or(value);
            let byte = u8::from_str_radix(hex, 16);
            output.push(byte.map_err(|_| unsupported("unk requires one hexadecimal byte"))?);
        }
        _ => return Err(unsupported(command)),
    }
    Ok(())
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
    let value = value.strip_prefix('#')?;
    if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(u32::from_str_radix(value, 16).ok()?.to_be_bytes())
}
