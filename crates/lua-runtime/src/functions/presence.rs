//! What Discord shows about the game.

use mlua::Lua;
use std::rc::Rc;

use crate::host::Host;
use crate::interpreter::error;

const FUNCTIONS: [&str; 5] = [
    "InitializeRPC",
    "UpdateDetails",
    "UpdateState",
    "UpdateLImage",
    "UpdateSImage",
];
const MAX_TEXT: usize = 256;

pub(super) fn register(lua: &Lua, host: &Rc<dyn Host>, allowed: bool) -> mlua::Result<()> {
    for name in FUNCTIONS {
        let host = host.clone();
        let function = lua.create_function(move |_, texts: (String, Option<String>)| {
            let (value, detail) = texts;
            if !allowed {
                return Err(error("Discord permission denied"));
            }
            if value.len() > MAX_TEXT || detail.as_ref().is_some_and(|text| text.len() > MAX_TEXT) {
                return Err(error("Discord field exceeds limit"));
            }
            host.presence(name, &value, detail.as_deref())
                .map_err(error)
        })?;
        lua.globals().set(name, function)?;
    }
    Ok(())
}
