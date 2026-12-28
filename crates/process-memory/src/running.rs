//! The running programs, read from one system snapshot. Listing them opens
//! nothing, so it needs no access rights to those programs.
use crate::windows::ProcessHandle;
use std::ffi::OsString;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};

const ERROR_NO_MORE_FILES: u32 = 18;
const MAX_PROCESSES: usize = 65_536;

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

/// The running programs. An incomplete list is an error.
pub fn programs() -> Result<Vec<Program>, String> {
    // SAFETY: takes no pointers; the returned handle is owned by this function.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: PROCESSENTRY32W is plain data for which all zeroes are valid.
    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut programs = Vec::new();
    // SAFETY: valid snapshot handle and a correctly sized, exclusively owned entry.
    let mut found = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
    while found && programs.len() < MAX_PROCESSES {
        let length = entry
            .szExeFile
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(entry.szExeFile.len());
        programs.push(Program {
            pid: entry.th32ProcessID,
            name: String::from_utf16_lossy(&entry.szExeFile[..length]),
        });
        // SAFETY: same valid handle and entry as above.
        found = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
    }
    // SAFETY: reads the calling thread's last error code only.
    let error = unsafe { GetLastError() };
    // SAFETY: closes the handle owned by this function exactly once.
    unsafe { CloseHandle(snapshot) };
    if found || error != ERROR_NO_MORE_FILES || programs.is_empty() {
        return Err("the list of running programs is incomplete".into());
    }
    Ok(programs)
}

fn open(pid: u32, rights: u32) -> Option<ProcessHandle> {
    // SAFETY: scalar access mask and PID; the handle is not inherited.
    let handle = unsafe { OpenProcess(rights, 0, pid) };
    (!handle.is_null()).then(|| ProcessHandle(handle))
}

fn image_path(process: &ProcessHandle) -> Option<PathBuf> {
    let mut name = vec![0_u16; 32_768];
    let mut length = name.len() as u32;
    // SAFETY: valid handle, and a buffer with its explicit capacity.
    let read =
        unsafe { QueryFullProcessImageNameW(process.0, 0, name.as_mut_ptr(), &mut length) } != 0;
    read.then(|| PathBuf::from(OsString::from_wide(&name[..length as usize])))
}

/// Full path of a running program, or `None` when it ended or cannot be read.
pub fn program_path(pid: u32) -> Option<PathBuf> {
    image_path(&open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?)
}

/// Waits until a program ends. Returns at once when it is not running.
pub fn wait_for_exit(pid: u32) {
    if let Some(process) = open(pid, PROCESS_SYNCHRONIZE) {
        // SAFETY: valid handle opened with the right to wait for it.
        unsafe { WaitForSingleObject(process.0, INFINITE) };
    }
}

/// Ends a program only if it is `expected`, a canonical path. The path is read
/// from the handle that is ended, so a reused PID cannot end another program.
pub fn end_program(pid: u32, expected: &Path) -> bool {
    let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE;
    let Some(process) = open(pid, rights) else {
        return false;
    };
    let is_expected = image_path(&process)
        .and_then(|path| path.canonicalize().ok())
        .is_some_and(|path| path == expected);
    // SAFETY: valid handle opened with the rights to end the program and wait.
    is_expected
        && unsafe {
            TerminateProcess(process.0, 0) != 0
                && WaitForSingleObject(process.0, 5_000) == WAIT_OBJECT_0
        }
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
        let path = super::program_path(own).unwrap().canonicalize().unwrap();
        assert_eq!(
            path,
            std::env::current_exe().unwrap().canonicalize().unwrap()
        );
        assert!(!super::end_program(own, &path.with_file_name("other.exe")));
    }
}
