//! Reads the running programs from `/proc`.

use std::path::Path;
use std::time::{Duration, Instant};

use super::command_line::{file_name, is_same, program};
use super::{MAX_PROGRAMS, Program};

const END_LIMIT: Duration = Duration::from_secs(5);

/// The running programs. An incomplete list is an error.
pub fn programs() -> Result<Vec<Program>, String> {
    let mut programs = Vec::new();
    for entry in std::fs::read_dir("/proc").map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let Some(pid) = entry.file_name().to_str().and_then(|pid| pid.parse().ok()) else {
            continue;
        };
        // A program can end while the list is read.
        if let Some(name) = name(pid) {
            programs.push(Program { pid, name });
        }
        if programs.len() > MAX_PROGRAMS {
            return Err("the list of running programs is incomplete".into());
        }
    }
    if programs.is_empty() {
        return Err("the list of running programs is empty".into());
    }
    Ok(programs)
}

fn running(pid: u32) -> Option<String> {
    program(&std::fs::read(format!("/proc/{pid}/cmdline")).ok()?)
}

fn name(pid: u32) -> Option<String> {
    if let Some(program) = running(pid) {
        return Some(file_name(&program).to_owned());
    }
    let short = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    Some(short.trim_end().to_owned())
}

/// Whether a running program is the one of this path.
pub fn runs_from(pid: u32, path: &Path) -> bool {
    running(pid).is_some_and(|program| is_same(&program, path))
}

/// Ends a program only if it is `expected`, and waits until it is closed.
pub fn end_program(pid: u32, expected: &Path) -> bool {
    let Ok(target) = libc::pid_t::try_from(pid) else {
        return false;
    };
    if target <= 1 || !runs_from(pid, expected) {
        return false;
    }
    // SAFETY: takes only numbers. The system rejects programs of other users.
    if unsafe { libc::kill(target, libc::SIGKILL) } != 0 {
        return false;
    }
    let started = Instant::now();
    while !has_ended(pid) {
        if started.elapsed() >= END_LIMIT {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

/// A closed program stays in the list as `Z` until the one that started it notices.
fn has_ended(pid: u32) -> bool {
    let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return true;
    };
    // The name of the program comes before the state, in parentheses.
    let state = stat.rsplit(')').next().unwrap_or_default();
    state.trim_start().starts_with(['Z', 'X'])
}
