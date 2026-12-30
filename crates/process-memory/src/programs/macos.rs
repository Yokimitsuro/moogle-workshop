//! Asks the system tool `ps` for the running programs.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use super::command_line::{behind_loader, file_name, is_same};
use super::{MAX_PROGRAMS, Program};

const END_LIMIT: Duration = Duration::from_secs(5);
/// The path of a program. The ones of Windows that Wine runs also write theirs here.
const PROGRAM: &str = "comm=";
/// The same with its arguments.
const COMMAND_LINE: &str = "args=";

/// One line for each process, with its number and one column.
fn list(column: &str, processes: &[&str]) -> Result<BTreeMap<u32, String>, String> {
    let answer = Command::new("/bin/ps")
        .args(processes)
        // Without `-ww` it cuts the long paths.
        .args(["-ww", "-o", "pid=", "-o", column])
        .output()
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&answer.stdout);
    let line = |line: &str| {
        let (pid, value) = line.trim().split_once(char::is_whitespace)?;
        Some((pid.parse().ok()?, value.trim().to_owned()))
    };
    Ok(text.lines().filter_map(line).collect())
}

/// Some versions of Wine only show their own loader, and the program comes in its arguments.
fn is_loader(program: &str) -> bool {
    let name = file_name(program);
    name.starts_with("wine") && !name.ends_with(".exe")
}

/// The path of each running program.
fn paths(processes: &[&str]) -> Result<BTreeMap<u32, String>, String> {
    let mut paths = list(PROGRAM, processes)?;
    if paths.values().any(|path| is_loader(path)) {
        let lines = list(COMMAND_LINE, processes)?;
        for (pid, path) in &mut paths {
            let line = lines.get(pid).filter(|_| is_loader(path));
            if let Some(program) = line.and_then(|line| behind_loader(line)) {
                *path = program.to_owned();
            }
        }
    }
    Ok(paths)
}

/// The running programs. An incomplete list is an error.
pub fn programs() -> Result<Vec<Program>, String> {
    let paths = paths(&["-ax"])?;
    if paths.is_empty() || paths.len() > MAX_PROGRAMS {
        return Err("the list of running programs is incomplete".into());
    }
    let program = |(pid, path): (u32, String)| Program {
        pid,
        name: file_name(&path).to_owned(),
    };
    Ok(paths.into_iter().map(program).collect())
}

/// Whether a running program is the one of this path.
pub fn runs_from(pid: u32, path: &Path) -> bool {
    let running = paths(&["-p", &pid.to_string()]).unwrap_or_default();
    running
        .get(&pid)
        .is_some_and(|program| is_same(program, path))
}

/// Ends a program only if it is `expected`, and waits until it is closed.
pub fn end_program(pid: u32, expected: &Path) -> bool {
    if pid <= 1 || !runs_from(pid, expected) {
        return false;
    }
    let ended = Command::new("/bin/kill")
        .args(["-KILL", &pid.to_string()])
        .status();
    if !ended.is_ok_and(|status| status.success()) {
        return false;
    }
    let started = Instant::now();
    while runs_from(pid, expected) {
        if started.elapsed() >= END_LIMIT {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}
