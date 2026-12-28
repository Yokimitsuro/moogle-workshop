//! Reads the running programs from `/proc`.

use std::path::Path;

use super::command_line::{file_name, is_same, program};
use super::{MAX_PROGRAMS, Program};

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

/// Ends a program only if it is `expected`.
pub fn end_program(pid: u32, expected: &Path) -> bool {
    let Ok(target) = libc::pid_t::try_from(pid) else {
        return false;
    };
    if target <= 1 || !runs_from(pid, expected) {
        return false;
    }
    // SAFETY: takes only numbers. The system rejects programs of other users.
    unsafe { libc::kill(target, libc::SIGKILL) == 0 }
}
