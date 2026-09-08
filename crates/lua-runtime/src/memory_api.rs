//! Little-endian, module-relative primitives. No pointer arithmetic is hidden here.
use super::{Host, Permissions, error};
use mlua::{Lua, Value};
use std::rc::Rc;

fn relative(address: i64, absolute: Option<bool>) -> mlua::Result<u64> {
    if absolute == Some(true) || address < 0 {
        return Err(error(
            "Only non-negative module-relative addresses are supported",
        ));
    }
    Ok(address as u64)
}

pub(crate) fn register(
    lua: &Lua,
    host: Rc<dyn Host>,
    permissions: &Permissions,
) -> mlua::Result<()> {
    for (name, size, floating) in [
        ("ReadByte", 1, false),
        ("ReadShort", 2, false),
        ("ReadInt", 4, false),
        ("ReadLong", 8, false),
        ("ReadFloat", 4, true),
        ("ReadDouble", 8, true),
    ] {
        let host = host.clone();
        let allowed = permissions.memory_read;
        lua.globals().set(
            name,
            lua.create_function(move |_, (address, absolute): (i64, Option<bool>)| {
                if !allowed {
                    return Err(error("Memory-read permission denied"));
                }
                let bytes = host
                    .read_memory(relative(address, absolute)?, size)
                    .map_err(error)?;
                if bytes.len() != size {
                    return Err(error("Incomplete memory read"));
                }
                let mut buffer = [0u8; 8];
                buffer[..size].copy_from_slice(&bytes);
                if floating {
                    let value = if size == 4 {
                        f32::from_le_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]) as f64
                    } else {
                        f64::from_le_bytes(buffer)
                    };
                    if !value.is_finite() {
                        return Err(error("Non-finite memory value"));
                    }
                    Ok(Value::Number(value))
                } else {
                    // ReadLong preserves all 64 bits through Lua's signed integer.
                    Ok(Value::Integer(u64::from_le_bytes(buffer) as i64))
                }
            })?,
        )?;
    }
    for (name, size, floating) in [
        ("WriteByte", 1, false),
        ("WriteShort", 2, false),
        ("WriteInt", 4, false),
        ("WriteLong", 8, false),
        ("WriteFloat", 4, true),
        ("WriteDouble", 8, true),
    ] {
        let host = host.clone();
        let allowed = permissions.memory_write;
        lua.globals().set(
            name,
            lua.create_function(
                move |_, (address, value, absolute): (i64, Value, Option<bool>)| {
                    if !allowed {
                        return Err(error("Memory-write permission denied"));
                    }
                    let address = relative(address, absolute)?;
                    let bytes = if floating {
                        let value = match value {
                            Value::Integer(n) => n as f64,
                            Value::Number(n) => n,
                            _ => return Err(error("Expected a numeric memory value")),
                        };
                        if !value.is_finite() || (size == 4 && !(value as f32).is_finite()) {
                            return Err(error("Non-finite or overflowing memory value"));
                        }
                        if size == 4 {
                            (value as f32).to_le_bytes().to_vec()
                        } else {
                            value.to_le_bytes().to_vec()
                        }
                    } else {
                        let Value::Integer(value) = value else {
                            return Err(error("Expected an integer memory value"));
                        };
                        if size < 8 && (value < 0 || value as u64 >= (1u64 << (size * 8))) {
                            return Err(error("Integer memory value is out of range"));
                        }
                        (value as u64).to_le_bytes()[..size].to_vec()
                    };
                    host.write_memory(address, &bytes).map_err(error)
                },
            )?,
        )?;
    }
    Ok(())
}
