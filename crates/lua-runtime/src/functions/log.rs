//! The messages of a script.

use mlua::{Lua, Value, Variadic};
use std::rc::Rc;

use crate::host::Host;
use crate::interpreter::error;

const MAX_MESSAGE: usize = 4_096;

pub(super) fn register(lua: &Lua, host: &Rc<dyn Host>) -> mlua::Result<()> {
    let console = host.clone();
    let console_print = move |_: &Lua, (message, _kind): (String, Option<i64>)| {
        if message.len() > MAX_MESSAGE {
            return Err(error("Lua log exceeds limit"));
        }
        console.log(&message);
        Ok(())
    };
    let host = host.clone();
    let print = move |_: &Lua, values: Variadic<Value>| {
        let mut message = String::new();
        for value in values {
            let text = text(&value)?;
            if message.len() + text.len() > MAX_MESSAGE {
                return Err(error("Lua log exceeds limit"));
            }
            if !message.is_empty() {
                message.push('\t');
            }
            message.push_str(&text);
        }
        host.log(&message);
        Ok(())
    };
    let globals = lua.globals();
    globals.set("ConsolePrint", lua.create_function(console_print)?)?;
    globals.set("print", lua.create_function(print)?)
}

fn text(value: &Value) -> mlua::Result<String> {
    Ok(match value {
        Value::String(value) => value.to_str()?.to_owned(),
        Value::Integer(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::Boolean(value) => value.to_string(),
        Value::Nil => "nil".into(),
        _ => "<value>".into(),
    })
}
