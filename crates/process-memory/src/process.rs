//! Opens a running game and checks which program it is.

use std::ffi::OsString;
use std::io::Error;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
use windows_sys::Win32::System::ProcessStatus::{
    K32EnumProcessModules, K32GetModuleFileNameExW, K32GetModuleInformation, MODULEINFO,
};
use windows_sys::Win32::System::SystemInformation::{
    IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_UNKNOWN,
};
use windows_sys::Win32::System::Threading::{
    IsWow64Process2, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE, QueryFullProcessImageNameW,
    WaitForSingleObject,
};

const MAX_PATH_LETTERS: usize = 32_768;

pub(crate) fn os_error(context: &str) -> String {
    format!("{context}: {}", Error::last_os_error())
}

pub(crate) struct ProcessHandle(pub(crate) HANDLE);

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: OpenProcess returned this handle, and only this value closes it.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// The program, as it is in memory.
pub(crate) struct Module {
    handle: HANDLE,
    pub(crate) base: u64,
    pub(crate) size: u64,
}

impl ProcessHandle {
    pub(crate) fn open(pid: u32, write: bool) -> Result<Self, String> {
        let mut rights = PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_SYNCHRONIZE;
        if write {
            rights |= PROCESS_VM_WRITE | PROCESS_VM_OPERATION;
        }
        // SAFETY: it only takes numbers.
        let process = unsafe { OpenProcess(rights, 0, pid) };
        if process.is_null() {
            return Err(os_error("Cannot open the launched game"));
        }
        Ok(Self(process))
    }

    pub(crate) fn is_running(&self) -> bool {
        // SAFETY: the handle is open and can be waited for. It does not wait.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
    }

    pub(crate) fn check_x86_64(&self) -> Result<(), String> {
        let (mut process, mut native) = (0, 0);
        // SAFETY: the handle is open, and both outputs have the right type.
        let done = unsafe { IsWow64Process2(self.0, &mut process, &mut native) } != 0;
        if !done || process != IMAGE_FILE_MACHINE_UNKNOWN || native != IMAGE_FILE_MACHINE_AMD64 {
            return Err("Only native Windows AMD64 game processes are supported".into());
        }
        Ok(())
    }

    /// The path of the program that was started.
    pub(crate) fn path(&self) -> Result<PathBuf, String> {
        let mut name = vec![0_u16; MAX_PATH_LETTERS];
        let mut length = name.len() as u32;
        // SAFETY: `length` is the size of the output, which stays valid during the call.
        let done =
            unsafe { QueryFullProcessImageNameW(self.0, 0, name.as_mut_ptr(), &mut length) } != 0;
        if !done {
            return Err(os_error("Cannot identify game process"));
        }
        path(&name[..length as usize])
    }

    pub(crate) fn main_module(&self) -> Result<Module, String> {
        let mut module = null_mut();
        let mut needed = 0;
        // SAFETY: the output has space for one module, and the size says so.
        let done = unsafe {
            K32EnumProcessModules(self.0, &mut module, size_of::<HANDLE>() as u32, &mut needed)
        } != 0;
        if !done || module.is_null() {
            return Err(os_error("Cannot identify the game image base"));
        }
        // SAFETY: zeros are a valid MODULEINFO, which only has numbers and a pointer.
        let mut info: MODULEINFO = unsafe { zeroed() };
        // SAFETY: Windows returned the module, and the output has the size that is given.
        let done = unsafe {
            K32GetModuleInformation(self.0, module, &mut info, size_of::<MODULEINFO>() as u32)
        } != 0;
        if !done {
            return Err(os_error("Cannot inspect game image"));
        }
        Ok(Module {
            handle: module,
            base: info.lpBaseOfDll as u64,
            size: u64::from(info.SizeOfImage),
        })
    }

    pub(crate) fn module_path(&self, module: &Module) -> Result<PathBuf, String> {
        let mut name = vec![0_u16; MAX_PATH_LETTERS];
        // SAFETY: the module is of this process, and the output has the size that is given.
        let length = unsafe {
            K32GetModuleFileNameExW(self.0, module.handle, name.as_mut_ptr(), name.len() as u32)
        } as usize;
        if length == 0 || length >= name.len() {
            return Err("Cannot identify loaded module path".into());
        }
        path(&name[..length])
    }
}

fn path(name: &[u16]) -> Result<PathBuf, String> {
    PathBuf::from(OsString::from_wide(name))
        .canonicalize()
        .map_err(|error| error.to_string())
}
