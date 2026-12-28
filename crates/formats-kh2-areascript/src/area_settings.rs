//! The lines inside `AreaSettings`.

use crate::error::{AreaScriptError, source_error};
use crate::text::{fixed_ascii, parse_i16, parse_i32, require};

const WORLDS: [&str; 19] = [
    "ZZ", "ES", "TT", "DI", "HB", "BB", "HE", "AL", "MU", "PO", "LK", "LM", "DC", "WI", "NM", "WM",
    "CA", "TR", "EH",
];

/// The options of `SetJump`, in the order of the file, and their names in the errors.
const JUMP_OPTIONS: [(&str, &str); 6] = [
    ("Type", "jump type"),
    ("World", "world"),
    ("Area", "area"),
    ("Entrance", "entrance"),
    ("LocalSet", "local set"),
    ("FadeType", "fade type"),
];

pub(crate) fn compile(
    output: &mut Vec<u8>,
    tokens: &[String],
    line: usize,
) -> Result<(), AreaScriptError> {
    let Some((name, values)) = tokens.split_first() else {
        return Ok(());
    };
    let mut number = |code, field, usage| -> Result<(), AreaScriptError> {
        require(tokens, 2, line, usage)?;
        let value = parse_i16(&values[0], line, field)?;
        push(output, [code, value]);
        Ok(())
    };
    match name.as_str() {
        "SetProgressFlag" => number(0x02, "progress flag", "SetProgressFlag <flag>"),
        "SetMenuFlag" => number(0x03, "menu flag", "SetMenuFlag <value>"),
        "SetMember" => number(0x04, "member value", "SetMember <value>"),
        "SetUnk05" => number(0x05, "SetUnk05 value", "SetUnk05 <value>"),
        "SetPartyMenu" => number(0x07, "party-menu value", "SetPartyMenu <value>"),
        "SetEvent" => {
            require(tokens, 4, line, "SetEvent \"<event>\" Type <type>")?;
            if values[1] != "Type" {
                return Err(source_error(line, "SetEvent requires the Type keyword"));
            }
            push(output, [0, parse_i16(&values[2], line, "event type")?]);
            output.extend(fixed_ascii(&values[0], 4, line, "event", true)?);
            Ok(())
        }
        "SetInventory" => {
            if values.is_empty() {
                return Err(source_error(
                    line,
                    "expected SetInventory <item> [item ...]",
                ));
            }
            let count = i16::try_from(values.len())
                .map_err(|_| source_error(line, "SetInventory contains too many items"))?;
            push(output, [0x06, count]);
            for item in values {
                output.extend(parse_i32(item, line, "inventory item")?.to_le_bytes());
            }
            Ok(())
        }
        "SetUnkFlag" => {
            require(tokens, 1, line, "SetUnkFlag")?;
            push(output, [0x08]);
            Ok(())
        }
        "SetJump" => {
            push(output, [0x01, 0]);
            push(output, jump_values(values, line)?);
            Ok(())
        }
        name => Err(source_error(
            line,
            format!("unsupported AreaSettings command '{name}'"),
        )),
    }
}

/// What is not declared is zero.
fn jump_values(values: &[String], line: usize) -> Result<[i16; 6], AreaScriptError> {
    let (pairs, []) = values.as_chunks::<2>() else {
        return Err(source_error(
            line,
            "SetJump options must be declared as <name> <value> pairs",
        ));
    };
    let mut result = [None; JUMP_OPTIONS.len()];
    for [name, value] in pairs {
        let index = JUMP_OPTIONS.iter().position(|(option, _)| option == name);
        let index = index
            .ok_or_else(|| source_error(line, format!("unsupported SetJump option '{name}'")))?;
        if result[index].is_some() {
            return Err(source_error(
                line,
                format!("SetJump option '{name}' is declared more than once"),
            ));
        }
        result[index] = Some(if name == "World" {
            let world = WORLDS
                .iter()
                .position(|world| world.eq_ignore_ascii_case(value));
            world.ok_or_else(|| source_error(line, "unknown world identifier"))? as i16
        } else {
            parse_i16(value, line, JUMP_OPTIONS[index].1)?
        });
    }
    Ok(result.map(Option::unwrap_or_default))
}

fn push<const N: usize>(output: &mut Vec<u8>, values: [i16; N]) {
    output.extend(values.into_iter().flat_map(i16::to_le_bytes));
}
