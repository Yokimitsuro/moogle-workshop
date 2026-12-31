//! Starts the helper process and waits for its answer.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::helper::HELPER_ARGUMENT;
use super::jobs::Job;
use super::messages::{MAX_MESSAGE, Message, Output, Request};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// When to stop waiting. A large mod can need hours.
#[derive(Clone, Copy)]
enum Limit {
    Total(Duration),
    /// Since its last message.
    Silence(Duration),
}

/// The process never stays open without the application.
struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(crate) fn worker(job: &Job, request: Request) -> Result<Output, String> {
    job.check()?;
    let limit = match &request {
        Request::Lua { .. } => Limit::Total(Duration::from_secs(10)),
        _ => Limit::Silence(Duration::from_secs(60 * 60)),
    };
    let mut helper = start()?;
    let mut input = helper.0.stdin.take().ok_or("Worker stdin unavailable")?;
    serde_json::to_writer(&mut input, &request).map_err(|error| error.to_string())?;
    drop(input);
    let output = helper.0.stdout.take().ok_or("Worker stdout unavailable")?;
    let (sender, receiver) = mpsc::sync_channel(16);
    let reader = std::thread::spawn(move || {
        let mut output = BufReader::new(output);
        while let Some(message) = read_message(&mut output) {
            let is_last = !matches!(&message, Ok(Message::Progress { .. }));
            if sender.send(message).is_err() || is_last {
                break;
            }
        }
    });
    let result = wait(job, &receiver, limit);
    // It must be closed before its temporary folder is deleted.
    drop(helper);
    drop(receiver);
    let _ = reader.join();
    job.check()?;
    result
}

fn start() -> Result<Helper, String> {
    let mut command = Command::new(std::env::current_exe().map_err(|error| error.to_string())?);
    command
        .arg(HELPER_ARGUMENT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    Ok(Helper(command.spawn().map_err(|error| error.to_string())?))
}

/// Each message is one line.
fn read_message(output: &mut BufReader<ChildStdout>) -> Option<Result<Message, String>> {
    let mut line = Vec::new();
    match output.take(MAX_MESSAGE + 1).read_until(b'\n', &mut line) {
        Ok(0) => None,
        Ok(_) if line.len() as u64 <= MAX_MESSAGE => {
            Some(serde_json::from_slice(&line).map_err(|error| error.to_string()))
        }
        Ok(_) => Some(Err("Worker message exceeds limit".to_owned())),
        Err(error) => Some(Err(error.to_string())),
    }
}

fn wait(
    job: &Job,
    receiver: &Receiver<Result<Message, String>>,
    limit: Limit,
) -> Result<Output, String> {
    let mut since = Instant::now();
    let (Limit::Total(time) | Limit::Silence(time)) = limit;
    loop {
        job.check()?;
        if since.elapsed() > time {
            return Err("Import operation timed out".into());
        }
        match receiver.recv_timeout(Duration::from_millis(80)) {
            Ok(Ok(Message::Progress {
                stage,
                completed,
                total,
            })) => {
                job.progress(&stage, completed, total);
                if let Limit::Silence(_) = limit {
                    since = Instant::now();
                }
            }
            Ok(Ok(Message::Done(output))) => return Ok(*output),
            Ok(Ok(Message::Failed(error)) | Err(error)) => return Err(error),
            Err(RecvTimeoutError::Disconnected) => {
                return Err("Import worker stopped unexpectedly".into());
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}
