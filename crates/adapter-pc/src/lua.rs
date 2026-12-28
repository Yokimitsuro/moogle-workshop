//! Experimental live host boundary. Not registered with desktop Play until a
//! retail-build contract, lifecycle observation and consent UI are validated.
use moogle_lua_runtime::{Binding, Grant, Host, Permissions, supervisor::WorkerSession};
use moogle_process_memory::{MemoryPolicy, MemoryRange, ProcessMemory};
use std::{cell::RefCell, collections::VecDeque, path::Path, sync::atomic::AtomicBool};

/// Trusted application configuration, never deserialized from a mod/renderer.
/// RVAs must come from independently validated observations of this exact image.
pub struct BuildContract {
    pub executable_sha256: [u8; 32],
    pub image_size: u64,
    pub ranges: Vec<MemoryRange>,
    pub frame_counter_rva: u64,
    pub frames_per_second: u32,
    pub game_identity: u32,
}

struct LiveHost {
    memory: ProcessMemory,
    frame_counter_rva: u64,
    hertz: u32,
    game_identity: u32,
    logs: RefCell<VecDeque<String>>,
}

impl Host for LiveHost {
    fn game_id(&self) -> u32 {
        self.game_identity
    }

    fn hertz(&self) -> u32 {
        self.hertz
    }

    fn read_byte(&self, address: u64) -> Result<u8, String> {
        self.memory.read(address, 1).map(|b| b[0])
    }

    fn write_byte(&self, address: u64, value: u8) -> Result<(), String> {
        self.memory.write(address, &[value])
    }

    fn read_memory(&self, address: u64, length: usize) -> Result<Vec<u8>, String> {
        self.memory.read(address, length)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), String> {
        self.memory.write(address, bytes)
    }

    fn presence(&self, _: &str, _: &str, _: Option<&str>) -> Result<(), String> {
        Err("Discord presence is not implemented by this KH1 bridge".into())
    }

    fn log(&self, text: &str) {
        let mut logs = self.logs.borrow_mut();
        if logs.len() == 128 {
            logs.pop_front();
        }
        logs.push_back(text.chars().take(4096).collect());
    }
}

pub struct Kh1ScriptSession {
    worker: WorkerSession,
    host: LiveHost,
    grant: Grant,
    last_frame: u32,
    stopped: bool,
}

impl Kh1ScriptSession {
    /// A capability object, not an automatic launch/install operation.
    #[allow(clippy::too_many_arguments)]
    pub fn attach(
        worker_executable: &Path,
        game_executable: &Path,
        launched_pid: u32,
        profile: &str,
        source: &[u8],
        contract: BuildContract,
        grant: Grant,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        if grant.permissions.discord {
            return Err("Discord-capable sessions are not supported yet".into());
        }
        if !(1..=1000).contains(&contract.frames_per_second) {
            return Err("Invalid observed game frame rate".into());
        }
        let binding = Binding {
            script_sha256: format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(source)),
            profile: profile.into(),
            game: super::KH1_GAME.into(),
            build: format!("{:x}", HexDigest(contract.executable_sha256)),
        };
        if grant.binding != binding {
            return Err("Lua consent does not match this script/profile/game/build".into());
        }
        let policy = MemoryPolicy::new(contract.image_size, contract.ranges)?;
        policy.check(contract.frame_counter_rva, 4, false)?;
        let host = LiveHost {
            memory: ProcessMemory::attach(
                launched_pid,
                game_executable,
                contract.executable_sha256,
                policy,
                grant.permissions.memory_write,
            )?,
            frame_counter_rva: contract.frame_counter_rva,
            hertz: contract.frames_per_second,
            game_identity: contract.game_identity,
            logs: RefCell::new(VecDeque::new()),
        };
        let last_frame = frame_counter(&host)?;
        let mut worker = WorkerSession::start(
            worker_executable,
            source,
            binding,
            grant.clone(),
            &host,
            cancel,
        )?;
        worker.initialize(&grant, &host, cancel)?;
        Ok(Self {
            worker,
            host,
            grant,
            last_frame,
            stopped: false,
        })
    }

    /// Poll off the UI thread. A wall-clock timer never fabricates game callbacks.
    /// Caller must stop every script in a profile if any session fails.
    pub fn poll(&mut self, current_grant: &Grant, cancel: &AtomicBool) -> Result<bool, String> {
        let result = (|| {
            if self.stopped {
                return Err("Lua session is stopped".into());
            }
            if cancel.load(std::sync::atomic::Ordering::Acquire)
                || current_grant.binding != self.grant.binding
                || current_grant.permissions != self.grant.permissions
            {
                return Err("Lua session cancelled or consent revoked".into());
            }
            self.host.memory.alive()?;
            let frame = frame_counter(&self.host)?;
            if frame == self.last_frame {
                return Ok(false);
            }
            self.last_frame = frame;
            // At most one callback for an observed tick; never replay a backlog.
            self.worker.frame(current_grant, &self.host, cancel)?;
            Ok(true)
        })();
        if result.is_err() {
            self.stop();
        }
        result
    }

    pub fn stop(&mut self) {
        self.stopped = true;
        self.worker.stop();
    }

    pub fn take_logs(&self) -> Vec<String> {
        self.host.logs.borrow_mut().drain(..).collect()
    }

    pub fn permissions(&self) -> &Permissions {
        &self.grant.permissions
    }
}

fn frame_counter(host: &LiveHost) -> Result<u32, String> {
    let bytes = host.memory.read(host.frame_counter_rva, 4)?;
    Ok(u32::from_le_bytes(
        bytes.try_into().map_err(|_| "Incomplete frame counter")?,
    ))
}

struct HexDigest([u8; 32]);

impl std::fmt::LowerHex for HexDigest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}
