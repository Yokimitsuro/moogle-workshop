//! Private, length-bounded pipe protocol. Workers have NO game process handle.
use crate::{Binding, Grant, Host, MAX_SOURCE_BYTES, ScriptRuntime};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    io::{self, BufRead, Read, Write},
    rc::Rc,
};

pub const ARGUMENT: &str = "--moogle-lua-worker";
pub(crate) const MAX_PACKET: u64 = 64 * 1024;
const MAX_BOOTSTRAP: u64 = 2 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub(crate) struct Bootstrap {
    pub source: Vec<u8>,
    pub binding: Binding,
    pub grant: Grant,
    pub game_id: u32,
    pub hertz: u32,
}
#[derive(Serialize, Deserialize)]
pub(crate) enum Command {
    Initialize,
    Frame,
}
#[derive(Serialize, Deserialize)]
pub(crate) enum Request {
    Read {
        address: u64,
        length: usize,
    },
    Write {
        address: u64,
        bytes: Vec<u8>,
    },
    Presence {
        operation: String,
        value: String,
        detail: Option<String>,
    },
    Log(String),
}
#[derive(Serialize, Deserialize)]
pub(crate) enum Message {
    Call(Request),
    Done,
    Failed(String),
}
#[derive(Serialize, Deserialize)]
pub(crate) struct Reply(pub Result<Vec<u8>, String>);

pub(crate) fn receive<T: serde::de::DeserializeOwned>(
    input: &mut impl BufRead,
    limit: u64,
) -> Result<T, String> {
    let mut packet = Vec::new();
    let count = (&mut *input)
        .take(limit + 1)
        .read_until(b'\n', &mut packet)
        .map_err(|e| e.to_string())?;
    if count == 0 {
        return Err("Lua pipe closed".into());
    }
    if count as u64 > limit || packet.last() != Some(&b'\n') {
        return Err("Invalid or oversized Lua packet".into());
    }
    serde_json::from_slice(&packet).map_err(|e| e.to_string())
}
pub(crate) fn send(output: &mut impl Write, value: &impl Serialize) -> Result<(), String> {
    serde_json::to_writer(&mut *output, value).map_err(|e| e.to_string())?;
    output
        .write_all(b"\n")
        .and_then(|()| output.flush())
        .map_err(|e| e.to_string())
}

struct PipeHost<R, W> {
    input: Rc<RefCell<R>>,
    output: Rc<RefCell<W>>,
    game_id: u32,
    hertz: u32,
    failure: RefCell<Option<String>>,
}
impl<R: BufRead, W: Write> PipeHost<R, W> {
    fn request(&self, request: Request) -> Result<Vec<u8>, String> {
        if let Some(error) = self.failure.borrow().as_ref() {
            return Err(error.clone());
        }
        let result = (|| {
            send(&mut *self.output.borrow_mut(), &Message::Call(request))?;
            let reply: Reply = receive(&mut *self.input.borrow_mut(), MAX_PACKET)?;
            reply.0
        })();
        if let Err(error) = &result {
            *self.failure.borrow_mut() = Some(error.clone());
        }
        result
    }
}
impl<R: BufRead + 'static, W: Write + 'static> Host for PipeHost<R, W> {
    fn game_id(&self) -> u32 {
        self.game_id
    }
    fn hertz(&self) -> u32 {
        self.hertz
    }
    fn read_byte(&self, address: u64) -> Result<u8, String> {
        let bytes = self.read_memory(address, 1)?;
        bytes
            .first()
            .copied()
            .ok_or("Incomplete memory read".into())
    }
    fn write_byte(&self, address: u64, value: u8) -> Result<(), String> {
        self.write_memory(address, &[value])
    }
    fn read_memory(&self, address: u64, length: usize) -> Result<Vec<u8>, String> {
        self.request(Request::Read { address, length })
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), String> {
        self.request(Request::Write {
            address,
            bytes: bytes.to_vec(),
        })
        .map(|_| ())
    }
    fn presence(&self, operation: &str, value: &str, detail: Option<&str>) -> Result<(), String> {
        self.request(Request::Presence {
            operation: operation.into(),
            value: value.into(),
            detail: detail.map(str::to_owned),
        })
        .map(|_| ())
    }
    fn log(&self, message: &str) {
        let _ = self.request(Request::Log(message.into()));
    }
}

/// Called before constructing any UI. Syntax checking uses a different worker.
pub fn run_if_requested() -> bool {
    if std::env::args().nth(1).as_deref() != Some(ARGUMENT) {
        return false;
    }
    let input = Rc::new(RefCell::new(io::BufReader::new(io::stdin())));
    let output = Rc::new(RefCell::new(io::stdout()));
    let result = (|| -> Result<(), String> {
        let start: Bootstrap = receive(&mut *input.borrow_mut(), MAX_BOOTSTRAP)?;
        if start.source.len() > MAX_SOURCE_BYTES {
            return Err("Lua source exceeds limit".into());
        }
        let host = Rc::new(PipeHost {
            input: input.clone(),
            output: output.clone(),
            game_id: start.game_id,
            hertz: start.hertz,
            failure: RefCell::new(None),
        });
        let mut runtime =
            ScriptRuntime::new(&start.source, start.binding, &start.grant, host.clone())
                .map_err(|e| e.to_string())?;
        send(&mut *output.borrow_mut(), &Message::Done)?;
        loop {
            let command: Command = receive(&mut *input.borrow_mut(), MAX_PACKET)?;
            match command {
                Command::Initialize => runtime.initialize(&start.grant),
                Command::Frame => runtime.frame(&start.grant),
            }
            .map_err(|e| e.to_string())?;
            if let Some(error) = host.failure.borrow().as_ref() {
                return Err(error.clone());
            }
            send(&mut *output.borrow_mut(), &Message::Done)?;
        }
    })();
    if let Err(error) = result {
        let _ = send(
            &mut *output.borrow_mut(),
            &Message::Failed(error.chars().take(4096).collect()),
        );
    }
    true
}
