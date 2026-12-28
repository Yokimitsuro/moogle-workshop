//! Runs one script.

use mlua::{Function, Lua};
use std::cell::Cell;
use std::rc::Rc;

use crate::functions;
use crate::grant::{Binding, Grant, Permissions};
use crate::host::Host;
use crate::interpreter::{check_source, error, interpreter, limit_instructions, script};

pub struct ScriptRuntime {
    lua: Lua,
    binding: Binding,
    permissions: Permissions,
    instructions: Rc<Cell<u64>>,
    initialized: bool,
    revoked: bool,
}

impl ScriptRuntime {
    /// Loads a script. The person must have allowed this exact script, for the same profile
    /// and version of the game.
    pub fn new(
        source: &[u8],
        binding: Binding,
        grant: &Grant,
        host: Rc<dyn Host>,
    ) -> mlua::Result<Self> {
        check_source(source)?;
        if !grant.covers(source, &binding) {
            return Err(error(
                "Lua execution grant is missing, stale or belongs to another build",
            ));
        }
        let lua = interpreter()?;
        let instructions = limit_instructions(&lua)?;
        functions::register(&lua, &host, &grant.permissions)?;
        script(&lua, source).exec()?;
        Ok(Self {
            lua,
            binding,
            permissions: grant.permissions.clone(),
            instructions,
            initialized: false,
            revoked: false,
        })
    }

    pub fn revoke(&mut self) {
        self.revoked = true;
    }

    pub fn initialize(&mut self, grant: &Grant) -> mlua::Result<()> {
        if self.initialized {
            return Err(error("Lua script is already initialized"));
        }
        self.call("_OnInit", grant)?;
        self.initialized = true;
        Ok(())
    }

    pub fn frame(&mut self, grant: &Grant) -> mlua::Result<()> {
        if !self.initialized {
            return Err(error("Lua script is not initialized"));
        }
        self.call("_OnFrame", grant)
    }

    /// After an error, the script does not run again.
    fn call(&mut self, name: &str, grant: &Grant) -> mlua::Result<()> {
        if self.revoked || self.binding != grant.binding || self.permissions != grant.permissions {
            self.revoked = true;
            return Err(error("Lua execution grant revoked"));
        }
        self.instructions.set(0);
        let function = self.lua.globals().get::<Option<Function>>(name);
        let result = function.and_then(|function| match function {
            Some(function) => function.call::<()>(()),
            None => Ok(()),
        });
        self.revoked = result.is_err();
        result
    }
}
