//! The functions that a script can use.

mod log;
mod memory;
mod presence;

use mlua::Lua;
use std::rc::Rc;

use crate::grant::Permissions;
use crate::host::Host;
use crate::interpreter::error;

pub(crate) fn register(
    lua: &Lua,
    host: &Rc<dyn Host>,
    permissions: &Permissions,
) -> mlua::Result<()> {
    let globals = lua.globals();
    globals.set("GAME_ID", host.game_id())?;
    // Scripts can check this, so it does not pretend to be LuaBackend.
    globals.set("ENGINE_TYPE", "MOOGLE_WORKSHOP")?;
    globals.set("ENGINE_VERSION", 1)?;
    let hertz = host.hertz();
    if !(1..=1_000).contains(&hertz) {
        return Err(error("Invalid adapter frame rate"));
    }
    globals.set("GetHertz", lua.create_function(move |_, ()| Ok(hertz))?)?;
    memory::register(lua, host, permissions)?;
    presence::register(lua, host, permissions.discord)?;
    log::register(lua, host)
}
