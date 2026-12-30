//! The running programs. Reading the list does not need access to them.

#[cfg(any(target_os = "linux", target_os = "macos", test))]
mod command_line;
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
#[allow(unsafe_code)]
mod open;
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{end_program, programs, runs_from};
#[cfg(target_os = "macos")]
pub use macos::{end_program, programs, runs_from};
#[cfg(windows)]
pub use open::open_program;
#[cfg(windows)]
pub use windows::{end_program, programs, runs_from, wait_for_exit};

const MAX_PROGRAMS: usize = 65_536;

#[derive(Debug, Clone)]
pub struct Program {
    pub pid: u32,
    /// File name such as `explorer.exe`.
    pub name: String,
}

/// File names of the running programs. An incomplete list is an error.
pub fn running_programs() -> Result<Vec<String>, String> {
    Ok(programs()?
        .into_iter()
        .map(|program| program.name)
        .collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_test_program_itself_is_listed() {
        let own = std::env::current_exe().unwrap();
        let own = own.file_name().unwrap().to_string_lossy();
        let names = super::running_programs().unwrap();
        assert!(names.iter().any(|name| name.eq_ignore_ascii_case(&own)));
        assert!(names.len() > 5);
    }

    #[test]
    fn a_program_is_not_ended_when_its_path_is_another() {
        let own = std::process::id();
        let path = std::env::current_exe().unwrap().canonicalize().unwrap();
        assert!(super::runs_from(own, &path));
        let other = path.with_file_name("other.exe");
        assert!(!super::runs_from(own, &other));
        assert!(!super::end_program(own, &other));
    }
}
