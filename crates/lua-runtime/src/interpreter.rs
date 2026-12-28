//! A Lua interpreter without access to files, programs or the network.

use mlua::chunk::{Chunk, ChunkMode};
use mlua::{HookTriggers, Lua, LuaOptions, StdLib, Table, Value, VmState};
use std::cell::Cell;
use std::rc::Rc;

pub const MAX_SOURCE_BYTES: usize = 256 * 1024;
const MAX_MEMORY: usize = 16 * 1024 * 1024;
/// A script that needs more in one call is stopped.
const MAX_INSTRUCTIONS: u64 = 1_000_000;
const INSTRUCTIONS_PER_CHECK: u32 = 1_000;
const REMOVED: [&str; 10] = [
    "io",
    "os",
    "package",
    "require",
    "debug",
    "dofile",
    "loadfile",
    "load",
    "collectgarbage",
    "coroutine",
];

pub(crate) fn error(message: impl Into<String>) -> mlua::Error {
    mlua::Error::RuntimeError(message.into())
}

pub(crate) fn interpreter() -> mlua::Result<Lua> {
    let lua = Lua::new_with(
        StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8,
        LuaOptions::default(),
    )?;
    lua.set_memory_limit(MAX_MEMORY)?;
    let globals = lua.globals();
    for name in REMOVED {
        globals.set(name, Value::Nil)?;
    }
    globals.get::<Table>("string")?.set("dump", Value::Nil)?;
    Ok(lua)
}

/// Counts the instructions of a script. The counter goes back to zero before each call.
pub(crate) fn limit_instructions(lua: &Lua) -> mlua::Result<Rc<Cell<u64>>> {
    let used = Rc::new(Cell::new(0_u64));
    let counter = used.clone();
    let triggers = HookTriggers::new().every_nth_instruction(INSTRUCTIONS_PER_CHECK);
    lua.set_hook(triggers, move |_, _| {
        let total = counter.get() + u64::from(INSTRUCTIONS_PER_CHECK);
        counter.set(total);
        if total > MAX_INSTRUCTIONS {
            return Err(error("Lua instruction budget exceeded"));
        }
        Ok(VmState::Continue)
    })?;
    Ok(used)
}

/// Only text is accepted, because compiled code cannot be reviewed.
pub(crate) fn check_source(source: &[u8]) -> mlua::Result<()> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(error("Lua source exceeds 256 KiB"));
    }
    if source.starts_with(b"\x1b") {
        return Err(error("Lua bytecode is not accepted"));
    }
    Ok(())
}

pub(crate) fn script<'a>(lua: &Lua, source: &'a [u8]) -> Chunk<'a> {
    lua.load(source)
        .set_name("mod.lua")
        .set_mode(ChunkMode::Text)
}

/// Finds mistakes in the text of a script. It does not run it.
pub fn validate_source(source: &[u8]) -> mlua::Result<()> {
    check_source(source)?;
    script(&interpreter()?, source).into_function()?;
    Ok(())
}
