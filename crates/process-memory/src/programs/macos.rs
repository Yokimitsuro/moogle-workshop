//! Asks the system tool `ps` for the running programs.

use std::process::Command;

use super::{MAX_PROGRAMS, Program};

/// The running programs. An incomplete list is an error.
pub fn programs() -> Result<Vec<Program>, String> {
    let answer = Command::new("/bin/ps")
        // Without `-ww` it cuts the long paths.
        .args(["-axww", "-o", "pid=", "-o", "comm="])
        .output()
        .map_err(|error| error.to_string())?;
    if !answer.status.success() {
        return Err("the running programs cannot be listed".into());
    }
    let list = String::from_utf8_lossy(&answer.stdout);
    let programs = list.lines().filter_map(program).collect::<Vec<_>>();
    if programs.is_empty() || programs.len() > MAX_PROGRAMS {
        return Err("the list of running programs is incomplete".into());
    }
    Ok(programs)
}

/// A line has the number of the process and the path of its program.
fn program(line: &str) -> Option<Program> {
    let (pid, path) = line.trim().split_once(char::is_whitespace)?;
    Some(Program {
        pid: pid.parse().ok()?,
        name: path.trim().rsplit('/').next()?.to_owned(),
    })
}
