//! A synchronous actor for use OFF the UI thread. Owns, kills and reaps one worker.
//! Host implementations must bound their own callbacks; no untrusted code runs here.
use crate::{
    Binding, Grant, Host, MAX_SOURCE_BYTES,
    worker::{self, Bootstrap, Command, Message, Reply, Request},
};
use sha2::{Digest, Sha256};
use std::{
    io::{BufReader, Write},
    path::Path,
    process::{Child, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

const CALLBACK_DEADLINE: Duration = Duration::from_millis(250);
const STARTUP_DEADLINE: Duration = Duration::from_secs(5);
const MAX_HOST_CALLS: usize = 4096;

pub struct WorkerSession {
    child: Option<Child>,
    input: Option<mpsc::SyncSender<Vec<u8>>>,
    output: mpsc::Receiver<Result<Message, String>>,
    reader: Option<JoinHandle<()>>,
    writer: Option<JoinHandle<()>>,
    grant: Grant,
    initialized: bool,
}
impl WorkerSession {
    /// The executable MUST be the trusted manager/helper, never a mod-supplied path.
    pub fn start(
        executable: &Path,
        source: &[u8],
        binding: Binding,
        grant: Grant,
        host: &dyn Host,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        if cancel.load(Ordering::Acquire) {
            return Err("Lua execution cancelled".into());
        }
        if source.len() > MAX_SOURCE_BYTES
            || binding != grant.binding
            || binding.script_sha256 != format!("{:x}", Sha256::digest(source))
            || [&binding.profile, &binding.game, &binding.build]
                .iter()
                .any(|s| s.is_empty() || s.len() > 256)
        {
            return Err("Lua execution grant is invalid or stale".into());
        }
        let mut command = std::process::Command::new(executable);
        command
            .arg(worker::ARGUMENT)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn().map_err(|e| e.to_string())?;
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Missing Lua worker pipes".into());
        };
        let (input, packets) = mpsc::sync_channel::<Vec<u8>>(1);
        let writer = std::thread::spawn(move || {
            while let Ok(packet) = packets.recv() {
                if stdin
                    .write_all(&packet)
                    .and_then(|_| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        // Unbounded channel is avoided even for a compromised/misbehaving child.
        let (messages, output) = mpsc::sync_channel(2);
        let reader = std::thread::spawn(move || {
            let mut stream = BufReader::new(stdout);
            loop {
                let message = worker::receive(&mut stream, worker::MAX_PACKET);
                let done = message.is_err();
                // Never let joining the reader depend on draining a full queue.
                match messages.try_send(message) {
                    Ok(()) if !done => {}
                    _ => break,
                }
            }
        });
        let mut session = Self {
            child: Some(child),
            input: Some(input),
            output,
            reader: Some(reader),
            writer: Some(writer),
            grant: grant.clone(),
            initialized: false,
        };
        session.send(&Bootstrap {
            source: source.to_vec(),
            binding,
            grant,
            game_id: host.game_id(),
            hertz: host.hertz(),
        })?;
        session.exchange(host, cancel, STARTUP_DEADLINE)?;
        Ok(session)
    }
    pub fn initialize(
        &mut self,
        grant: &Grant,
        host: &dyn Host,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        if self.initialized {
            self.stop();
            return Err("Lua already initialized".into());
        }
        self.call(Command::Initialize, grant, host, cancel)?;
        self.initialized = true;
        Ok(())
    }
    /// Call only on an adapter-observed game tick. This is NOT a 60 Hz timer.
    pub fn frame(
        &mut self,
        grant: &Grant,
        host: &dyn Host,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        if !self.initialized {
            self.stop();
            return Err("Lua is not initialized".into());
        }
        self.call(Command::Frame, grant, host, cancel)
    }
    fn call(
        &mut self,
        command: Command,
        grant: &Grant,
        host: &dyn Host,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let result = (|| {
            if grant.binding != self.grant.binding || grant.permissions != self.grant.permissions {
                return Err("Lua execution grant revoked".into());
            }
            self.send(&command)?;
            self.exchange(host, cancel, CALLBACK_DEADLINE)
        })();
        if result.is_err() {
            self.stop();
        }
        result
    }
    fn send(&self, value: &impl serde::Serialize) -> Result<(), String> {
        let mut bytes = Vec::new();
        worker::send(&mut bytes, value)?;
        self.input
            .as_ref()
            .ok_or("Lua worker stopped")?
            .try_send(bytes)
            .map_err(|_| "Lua worker input stalled".into())
    }
    fn exchange(
        &mut self,
        host: &dyn Host,
        cancel: &AtomicBool,
        timeout: Duration,
    ) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        let mut calls = 0;
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err("Lua execution cancelled".into());
            }
            let now = Instant::now();
            if now >= deadline {
                return Err("Lua worker exceeded its deadline".into());
            }
            match self
                .output
                .recv_timeout((deadline - now).min(Duration::from_millis(10)))
            {
                Ok(Ok(Message::Done)) => return Ok(()),
                Ok(Ok(Message::Failed(error))) | Ok(Err(error)) => return Err(error),
                Ok(Ok(Message::Call(request))) => {
                    calls += 1;
                    if calls > MAX_HOST_CALLS {
                        return Err("Lua host-call limit exceeded".into());
                    }
                    // Validate permissions in the trusted process as well as the worker.
                    let result = dispatch(host, &self.grant, request);
                    let failed = result.as_ref().err().cloned();
                    self.send(&Reply(result))?;
                    if let Some(error) = failed {
                        return Err(error);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("Lua worker pipe closed".into());
                }
            }
        }
    }
    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.input.take();
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}
impl Drop for WorkerSession {
    fn drop(&mut self) {
        self.stop();
    }
}

fn dispatch(host: &dyn Host, grant: &Grant, request: Request) -> Result<Vec<u8>, String> {
    match request {
        Request::Read { address, length } => {
            if !grant.permissions.memory_read
                || length == 0
                || length > 4096
                || address.checked_add(length as u64).is_none()
            {
                return Err("Lua read denied".into());
            }
            let bytes = host.read_memory(address, length)?;
            if bytes.len() != length {
                return Err("Incomplete host read".into());
            }
            Ok(bytes)
        }
        Request::Write { address, bytes } => {
            if !grant.permissions.memory_write
                || bytes.is_empty()
                || bytes.len() > 4096
                || address.checked_add(bytes.len() as u64).is_none()
            {
                return Err("Lua write denied".into());
            }
            host.write_memory(address, &bytes)?;
            Ok(Vec::new())
        }
        Request::Presence {
            operation,
            value,
            detail,
        } => {
            if !grant.permissions.discord
                || ![
                    "InitializeRPC",
                    "UpdateDetails",
                    "UpdateState",
                    "UpdateLImage",
                    "UpdateSImage",
                ]
                .contains(&operation.as_str())
                || value.len() > 256
                || detail.as_ref().is_some_and(|s| s.len() > 256)
            {
                return Err("Lua Discord request denied".into());
            }
            host.presence(&operation, &value, detail.as_deref())?;
            Ok(Vec::new())
        }
        Request::Log(message) => {
            if message.len() > 4096 {
                return Err("Lua log exceeds limit".into());
            }
            host.log(&message);
            Ok(Vec::new())
        }
    }
}
