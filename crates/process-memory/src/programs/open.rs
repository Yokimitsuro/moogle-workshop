//! Opens a program as the desktop does it.

use std::io;
use std::iter::once;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CANCELLED: i32 = 1223;

/// Opens a program in a folder. Windows can ask the player first, for example the first time
/// that it opens a downloaded one. An answer of no is not an error.
pub fn open_program(program: &Path, folder: &Path) -> Result<(), String> {
    let (program, folder) = (wide(program)?, wide(folder)?);
    // The desktop needs a thread prepared in its own way.
    let opening = std::thread::spawn(move || {
        // SAFETY: the reserved pointer is null, and a success is balanced below.
        let prepared = unsafe {
            CoInitializeEx(
                std::ptr::null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            )
        };
        let result = execute(&program, &folder);
        if prepared >= 0 {
            // SAFETY: this thread was prepared above.
            unsafe { CoUninitialize() };
        }
        result
    });
    opening
        .join()
        .map_err(|_| "the program could not be opened".to_owned())?
}

fn execute(program: &[u16], folder: &[u16]) -> Result<(), String> {
    let mut information = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: program.as_ptr(),
        lpDirectory: folder.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: the structure has its own size, and both texts end in zero and live until the end.
    if unsafe { ShellExecuteExW(&mut information) } != 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(CANCELLED) {
        return Ok(());
    }
    Err(error.to_string())
}

fn wide(path: &Path) -> Result<Vec<u16>, String> {
    let text: Vec<u16> = path.as_os_str().encode_wide().collect();
    if text.contains(&0) {
        return Err("invalid path".into());
    }
    Ok(text.into_iter().chain(once(0)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without anything to do, this program of Windows closes without showing a window.
    #[test]
    fn a_program_opens() {
        let system = std::env::var("SystemRoot").unwrap();
        let folder = Path::new(&system).join("System32");
        open_program(&folder.join("rundll32.exe"), &folder).unwrap();
    }

    #[test]
    fn a_missing_program_is_an_error() {
        let folder = std::env::temp_dir();
        assert!(open_program(&folder.join("moogle-missing.exe"), &folder).is_err());
        assert!(wide(Path::new("a\0b")).is_err());
    }
}
