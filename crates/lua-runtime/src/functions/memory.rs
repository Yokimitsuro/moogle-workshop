//! Reads and writes the memory of the game. The addresses start at its program.

use mlua::{Lua, Value};
use std::rc::Rc;

use crate::grant::Permissions;
use crate::host::Host;
use crate::interpreter::error;

/// The end of the function names, the bytes of the value, and if it has decimals.
const TYPES: [(&str, usize, bool); 6] = [
    ("Byte", 1, false),
    ("Short", 2, false),
    ("Int", 4, false),
    ("Long", 8, false),
    ("Float", 4, true),
    ("Double", 8, true),
];

pub(super) fn register(
    lua: &Lua,
    host: &Rc<dyn Host>,
    permissions: &Permissions,
) -> mlua::Result<()> {
    let globals = lua.globals();
    for (name, size, decimals) in TYPES {
        let (reader, allowed) = (host.clone(), permissions.memory_read);
        let read = move |_: &Lua, (address, absolute): (i64, Option<bool>)| {
            if !allowed {
                return Err(error("Memory-read permission denied"));
            }
            let address = relative(address, absolute)?;
            decode(
                &reader.read_memory(address, size).map_err(error)?,
                size,
                decimals,
            )
        };
        let (writer, allowed) = (host.clone(), permissions.memory_write);
        let write = move |_: &Lua, (address, value, absolute): (i64, Value, Option<bool>)| {
            if !allowed {
                return Err(error("Memory-write permission denied"));
            }
            let address = relative(address, absolute)?;
            let bytes = encode(&value, size, decimals)?;
            writer.write_memory(address, &bytes).map_err(error)
        };
        globals.set(format!("Read{name}"), lua.create_function(read)?)?;
        globals.set(format!("Write{name}"), lua.create_function(write)?)?;
    }
    Ok(())
}

fn relative(address: i64, absolute: Option<bool>) -> mlua::Result<u64> {
    match u64::try_from(address) {
        Ok(address) if absolute != Some(true) => Ok(address),
        _ => Err(error(
            "Only non-negative module-relative addresses are supported",
        )),
    }
}

fn decode(bytes: &[u8], size: usize, decimals: bool) -> mlua::Result<Value> {
    if bytes.len() != size {
        return Err(error("Incomplete memory read"));
    }
    let mut buffer = [0_u8; 8];
    buffer[..size].copy_from_slice(bytes);
    let whole = u64::from_le_bytes(buffer);
    if !decimals {
        // Lua only has signed numbers. The 64 bits are the same.
        return Ok(Value::Integer(whole as i64));
    }
    let value = match size {
        4 => f64::from(f32::from_bits(whole as u32)),
        _ => f64::from_bits(whole),
    };
    if !value.is_finite() {
        return Err(error("Non-finite memory value"));
    }
    Ok(Value::Number(value))
}

fn encode(value: &Value, size: usize, decimals: bool) -> mlua::Result<Vec<u8>> {
    if decimals {
        let value = match value {
            Value::Integer(value) => *value as f64,
            Value::Number(value) => *value,
            _ => return Err(error("Expected a numeric memory value")),
        };
        let short = value as f32;
        if !value.is_finite() || (size == 4 && !short.is_finite()) {
            return Err(error("Non-finite or overflowing memory value"));
        }
        return Ok(match size {
            4 => short.to_le_bytes().to_vec(),
            _ => value.to_le_bytes().to_vec(),
        });
    }
    let Value::Integer(value) = *value else {
        return Err(error("Expected an integer memory value"));
    };
    if size < 8 && !(0..1_i64 << (size * 8)).contains(&value) {
        return Err(error("Integer memory value is out of range"));
    }
    Ok(value.to_le_bytes()[..size].to_vec())
}
