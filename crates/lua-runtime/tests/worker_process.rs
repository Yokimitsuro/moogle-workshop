//! Synthetic supervised-process regressions; never attach to a real game.
use moogle_lua_runtime::{Binding, Grant, Host, Permissions, supervisor::WorkerSession};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

struct MemoryHost {
    bytes: RefCell<[u8; 64]>,
    logs: RefCell<Vec<String>>,
}
impl Default for MemoryHost {
    fn default() -> Self {
        Self {
            bytes: RefCell::new([0; 64]),
            logs: RefCell::new(Vec::new()),
        }
    }
}
impl Host for MemoryHost {
    fn game_id(&self) -> u32 {
        1
    }
    fn hertz(&self) -> u32 {
        60
    }
    fn read_byte(&self, address: u64) -> Result<u8, String> {
        self.read_memory(address, 1).map(|b| b[0])
    }
    fn write_byte(&self, address: u64, value: u8) -> Result<(), String> {
        self.write_memory(address, &[value])
    }
    fn read_memory(&self, address: u64, length: usize) -> Result<Vec<u8>, String> {
        let start = usize::try_from(address).map_err(|e| e.to_string())?;
        let end = start.checked_add(length).ok_or("overflow")?;
        self.bytes
            .borrow()
            .get(start..end)
            .map(|b| b.to_vec())
            .ok_or("outside synthetic range".into())
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), String> {
        let start = usize::try_from(address).map_err(|e| e.to_string())?;
        let end = start.checked_add(bytes.len()).ok_or("overflow")?;
        self.bytes
            .borrow_mut()
            .get_mut(start..end)
            .ok_or("outside synthetic range")?
            .copy_from_slice(bytes);
        Ok(())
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
            profile: "synthetic-profile".into(),
            game: "synthetic-game".into(),
            build: "synthetic-build".into(),
        },
        permissions: Permissions {
            memory_read: true,
            memory_write: true,
            discord: false,
        },
    }
}
fn session(
    source: &[u8],
    grant: &Grant,
    host: &dyn Host,
    cancel: &AtomicBool,
) -> Result<WorkerSession, String> {
    WorkerSession::start(
        std::path::Path::new(env!("CARGO_BIN_EXE_moogle-lua-worker")),
        source,
        grant.binding.clone(),
        grant.clone(),
        host,
        cancel,
    )
}
#[test]
fn callbacks_execute_through_bounded_host_requests() {
    let source = br#"
        function _OnInit() WriteInt(8, 0x12345678); WriteFloat(16, 0.5); WriteLong(24, -1) end
        function _OnFrame()
            assert(ReadInt(8) == 0x12345678)
            assert(ReadFloat(16) == 0.5)
            assert(ReadLong(24) == -1)
            WriteShort(2, 65535); print('frame')
        end
    "#;
    let grant = grant(source);
    let host = MemoryHost::default();
    let cancel = AtomicBool::new(false);
    let mut session = session(source, &grant, &host, &cancel).unwrap();
    assert_eq!(*host.bytes.borrow(), [0; 64]);
    session.initialize(&grant, &host, &cancel).unwrap();
    session.frame(&grant, &host, &cancel).unwrap();
    assert_eq!(&host.bytes.borrow()[2..4], &[255, 255]);
    assert_eq!(*host.logs.borrow(), vec!["frame"]);
}
#[test]
fn protected_infinite_loop_is_killed_by_parent_deadline() {
    let source =
        b"function _OnFrame() while true do pcall(function() while true do end end) end end";
    let grant = grant(source);
    let host = MemoryHost::default();
    let cancel = AtomicBool::new(false);
    let mut session = session(source, &grant, &host, &cancel).unwrap();
    session.initialize(&grant, &host, &cancel).unwrap();
    let start = Instant::now();
    assert!(
        session
            .frame(&grant, &host, &cancel)
            .unwrap_err()
            .contains("deadline")
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(session.frame(&grant, &host, &cancel).is_err());
}
#[test]
fn cancellation_and_changed_permissions_revoke_session() {
    let source = b"function _OnFrame() WriteByte(1, 7) end";
    let grant = grant(source);
    let host = MemoryHost::default();
    let cancel = AtomicBool::new(false);
    let mut worker = session(source, &grant, &host, &cancel).unwrap();
    worker.initialize(&grant, &host, &cancel).unwrap();
    cancel.store(true, Ordering::Release);
    assert!(worker.frame(&grant, &host, &cancel).is_err());
    assert_eq!(host.bytes.borrow()[1], 0);
    cancel.store(false, Ordering::Release);
    let mut worker = session(source, &grant, &host, &cancel).unwrap();
    worker.initialize(&grant, &host, &cancel).unwrap();
    let mut changed = grant.clone();
    changed.permissions.memory_write = false;
    assert!(worker.frame(&changed, &host, &cancel).is_err());
    assert_eq!(host.bytes.borrow()[1], 0);
}
#[test]
fn never_interprets_absolute_addresses_or_truncates_values() {
    for statement in [
        "WriteByte(1, 256)",
        "WriteInt(1, -1)",
        "WriteFloat(1, 1e300)",
        "ReadByte(-1)",
        "ReadByte(1, true)",
        "ReadLong(60)",
        "WriteInt(62, 1)",
        "InitializeRPC('x')",
    ] {
        let source = format!("function _OnFrame() {statement} end").into_bytes();
        let grant = grant(&source);
        let host = MemoryHost::default();
        let cancel = AtomicBool::new(false);
        let mut worker = session(&source, &grant, &host, &cancel).unwrap();
        worker.initialize(&grant, &host, &cancel).unwrap();
        assert!(worker.frame(&grant, &host, &cancel).is_err(), "{statement}");
        assert_eq!(*host.bytes.borrow(), [0; 64]);
    }
}
#[test]
fn top_level_denial_cannot_be_hidden_with_pcall() {
    let source = b"pcall(function() ReadInt(1000) end)";
    let grant = grant(source);
    assert!(
        session(
            source,
            &grant,
            &MemoryHost::default(),
            &AtomicBool::new(false)
        )
        .is_err()
    );
}
