use super::*;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::rc::Rc;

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
    let source =
        b"function _OnInit() ConsolePrint('init') end function _OnFrame() print(ReadByte(16)) end";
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
