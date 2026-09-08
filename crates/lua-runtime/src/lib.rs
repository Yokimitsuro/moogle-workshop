//! Independent Lua 5.4 host. MUST run in a supervised worker, never the UI.
//! No game adapter or implicit process-memory / Discord access is provided.
use mlua::chunk::ChunkMode;
use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, Value, VmState};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::rc::Rc;

mod memory_api;
pub mod supervisor;
pub mod worker;

pub const MAX_SOURCE_BYTES: usize = 256 * 1024;
const MAX_MEMORY: usize = 16 * 1024 * 1024;
const INSTRUCTIONS: u64 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Binding {
    pub script_sha256: String,
    pub profile: String,
    pub game: String,
    pub build: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Permissions {
    pub memory_read: bool,
    pub memory_write: bool,
    pub discord: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Grant {
    pub binding: Binding,
    pub permissions: Permissions,
}

/// Supplied only by a verified build adapter. Address allowlists must be enforced
/// here independently of permissions: permission is not an arbitrary-memory grant.
pub trait Host {
    fn game_id(&self) -> u32;
    fn hertz(&self) -> u32;
    fn read_byte(&self, address: u64) -> Result<u8, String>;
    fn write_byte(&self, address: u64, value: u8) -> Result<(), String>;
    /// One bounded transfer. Multi-byte access must be implemented explicitly by
    /// the adapter, not emulated as potentially partial byte writes.
    fn read_memory(&self, address: u64, length: usize) -> Result<Vec<u8>, String> {
        if length == 1 {
            self.read_byte(address).map(|v| vec![v])
        } else {
            Err("Multi-byte reads are not supported by this host".into())
        }
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), String> {
        if let [value] = bytes {
            self.write_byte(address, *value)
        } else {
            Err("Multi-byte writes are not supported by this host".into())
        }
    }
    fn presence(&self, operation: &str, value: &str, detail: Option<&str>) -> Result<(), String>;
    fn log(&self, message: &str);
}

fn error(message: impl Into<String>) -> mlua::Error {
    mlua::Error::RuntimeError(message.into())
}

fn interpreter() -> mlua::Result<Lua> {
    let lua = Lua::new_with(
        StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8,
        LuaOptions::default(),
    )?;
    lua.set_memory_limit(MAX_MEMORY)?;
    // No filesystem, native modules, child processes, coroutines or dynamic code.
    for name in [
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
    ] {
        lua.globals().set(name, Value::Nil)?;
    }
    lua.globals()
        .get::<mlua::Table>("string")?
        .set("dump", Value::Nil)?;
    Ok(lua)
}

fn check_size(source: &[u8]) -> mlua::Result<()> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(error("Lua source exceeds 256 KiB"));
    }
    if source.starts_with(b"\x1b") {
        return Err(error("Lua bytecode is not accepted"));
    }
    Ok(())
}

/// Syntax only. Compilation does not evaluate globals, _OnInit or _OnFrame.
pub fn validate_source(source: &[u8]) -> mlua::Result<()> {
    check_size(source)?;
    let lua = interpreter()?;
    lua.load(source)
        .set_name("mod.lua")
        .set_mode(ChunkMode::Text)
        .into_function()?;
    Ok(())
}

pub struct ScriptRuntime {
    lua: Lua,
    binding: Binding,
    permissions: Permissions,
    instructions: Rc<Cell<u64>>,
    initialized: bool,
    revoked: bool,
}

impl ScriptRuntime {
    /// Explicit consent must match the current script, profile, game and build.
    /// Importing a mod is never a grant. No default compatibility identity is used.
    pub fn new(
        source: &[u8],
        binding: Binding,
        grant: &Grant,
        host: Rc<dyn Host>,
    ) -> mlua::Result<Self> {
        check_size(source)?;
        if binding != grant.binding
            || binding.script_sha256 != format!("{:x}", Sha256::digest(source))
            || binding.profile.is_empty()
            || binding.game.is_empty()
            || binding.build.is_empty()
        {
            return Err(error(
                "Lua execution grant is missing, stale or belongs to another build",
            ));
        }
        let lua = interpreter()?;
        let instructions = Rc::new(Cell::new(0_u64));
        let count = instructions.clone();
        lua.set_hook(
            HookTriggers::new().every_nth_instruction(1_000),
            move |_, _| {
                count.set(count.get().saturating_add(1_000));
                if count.get() > INSTRUCTIONS {
                    return Err(error("Lua instruction budget exceeded"));
                }
                Ok(VmState::Continue)
            },
        )?;
        let globals = lua.globals();
        globals.set("GAME_ID", host.game_id())?;
        // Do not impersonate a different runtime's compatibility/version contract.
        globals.set("ENGINE_TYPE", "MOOGLE_WORKSHOP")?;
        globals.set("ENGINE_VERSION", 1)?;
        let hertz = host.hertz();
        if !(1..=1_000).contains(&hertz) {
            return Err(error("Invalid adapter frame rate"));
        }
        globals.set("GetHertz", lua.create_function(move |_, ()| Ok(hertz))?)?;
        memory_api::register(&lua, host.clone(), &grant.permissions)?;
        for name in [
            "InitializeRPC",
            "UpdateDetails",
            "UpdateState",
            "UpdateLImage",
            "UpdateSImage",
        ] {
            let presence_host = host.clone();
            let allowed = grant.permissions.discord;
            globals.set(
                name,
                lua.create_function(move |_, (value, detail): (String, Option<String>)| {
                    if !allowed {
                        return Err(error("Discord permission denied"));
                    }
                    if value.len() > 256 || detail.as_ref().is_some_and(|text| text.len() > 256) {
                        return Err(error("Discord field exceeds limit"));
                    }
                    presence_host
                        .presence(name, &value, detail.as_deref())
                        .map_err(error)
                })?,
            )?;
        }
        let console_host = host.clone();
        globals.set(
            "ConsolePrint",
            lua.create_function(move |_, (message, _kind): (String, Option<i64>)| {
                if message.len() > 4_096 {
                    return Err(error("Lua log exceeds limit"));
                }
                console_host.log(&message);
                Ok(())
            })?,
        )?;
        globals.set(
            "print",
            lua.create_function(move |_, values: mlua::Variadic<Value>| {
                let mut message = String::new();
                for value in values {
                    let text = match value {
                        Value::String(value) => value.to_str()?.to_owned(),
                        Value::Integer(value) => value.to_string(),
                        Value::Number(value) => value.to_string(),
                        Value::Boolean(value) => value.to_string(),
                        Value::Nil => "nil".into(),
                        _ => "<value>".into(),
                    };
                    if message.len() + text.len() > 4_096 {
                        return Err(error("Lua log exceeds limit"));
                    }
                    if !message.is_empty() {
                        message.push('\t');
                    }
                    message.push_str(&text);
                }
                host.log(&message);
                Ok(())
            })?,
        )?;
        lua.load(source)
            .set_name("mod.lua")
            .set_mode(ChunkMode::Text)
            .exec()?;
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

    fn call(&mut self, name: &str, grant: &Grant) -> mlua::Result<()> {
        if self.revoked || self.binding != grant.binding || self.permissions != grant.permissions {
            self.revoked = true;
            return Err(error("Lua execution grant revoked"));
        }
        self.instructions.set(0);
        let result = (|| {
            if let Some(callback) = self.lua.globals().get::<Option<Function>>(name)? {
                callback.call::<()>(())?;
            }
            Ok(())
        })();
        if result.is_err() {
            self.revoked = true;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[derive(Default)]
    struct FakeHost {
        logs: RefCell<Vec<String>>,
    }
    impl Host for FakeHost {
        fn game_id(&self) -> u32 {
            1
        }
        fn hertz(&self) -> u32 {
            60
        }
        fn read_byte(&self, address: u64) -> Result<u8, String> {
            if address == 16 {
                Ok(7)
            } else {
                Err("Address outside adapter allowlist".into())
            }
        }
        fn write_byte(&self, _: u64, _: u8) -> Result<(), String> {
            Err("No writable ranges".into())
        }
        fn presence(&self, _: &str, _: &str, _: Option<&str>) -> Result<(), String> {
            Err("No Discord bridge".into())
        }
        fn log(&self, message: &str) {
            self.logs.borrow_mut().push(message.into());
        }
    }
    fn grant(source: &[u8]) -> Grant {
        Grant {
            binding: Binding {
                script_sha256: format!("{:x}", Sha256::digest(source)),
                profile: "profile-a".into(),
                game: "synthetic-game".into(),
                build: "fixture-1".into(),
            },
            permissions: Permissions {
                memory_read: true,
                memory_write: false,
                discord: false,
            },
        }
    }
    #[test]
    fn syntax_check_never_executes() {
        assert!(validate_source(b"error('must not run')").is_ok());
        assert!(validate_source(b"function broken(").is_err());
        assert!(validate_source(b"\x1bLua").is_err());
    }
    #[test]
    fn lifecycle_and_binding_revocation() {
        let source = b"function _OnInit() ConsolePrint('init') end function _OnFrame() print(ReadByte(16)) end";
        let grant = grant(source);
        let host = Rc::new(FakeHost::default());
        let mut runtime =
            ScriptRuntime::new(source, grant.binding.clone(), &grant, host.clone()).unwrap();
        runtime.initialize(&grant).unwrap();
        runtime.frame(&grant).unwrap();
        assert_eq!(*host.logs.borrow(), vec!["init", "7"]);
        runtime.revoke();
        assert!(runtime.frame(&grant).is_err());
    }
    #[test]
    fn denied_capabilities_and_limits() {
        for source in [
            &b"os.execute('echo forbidden')"[..],
            b"io.open('forbidden')",
            b"require('socket')",
            b"load('return 1')",
            b"ReadByte(17)",
            b"WriteByte(16, 1)",
            b"InitializeRPC('1')",
            b"while true do end",
            b"string.rep('x', 32000000)",
        ] {
            let grant = grant(source);
            assert!(
                ScriptRuntime::new(
                    source,
                    grant.binding.clone(),
                    &grant,
                    Rc::new(FakeHost::default())
                )
                .is_err()
            );
        }
    }
    #[test]
    fn rejects_grants_from_another_build_or_changed_script() {
        let source = b"return";
        let grant = grant(source);
        let mut binding = grant.binding.clone();
        binding.build = "other".into();
        assert!(ScriptRuntime::new(source, binding, &grant, Rc::new(FakeHost::default())).is_err());
        assert!(
            ScriptRuntime::new(
                b"print('changed')",
                grant.binding.clone(),
                &grant,
                Rc::new(FakeHost::default())
            )
            .is_err()
        );
    }
}
