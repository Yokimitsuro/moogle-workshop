//! All unsafe calls are bounded Win32 FFI; no injection, allocation, privilege
//! escalation, executable-page writes, VirtualProtectEx or pointer-chain access.
use super::MemoryPolicy;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom},
    mem::{size_of, zeroed},
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt},
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT},
    System::{
        Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory},
        Memory::{
            MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_READONLY, PAGE_READWRITE,
            PAGE_WRITECOPY, VirtualQueryEx,
        },
        ProcessStatus::{
            K32EnumProcessModules, K32GetModuleFileNameExW, K32GetModuleInformation, MODULEINFO,
        },
        SystemInformation::{IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_UNKNOWN},
        Threading::{
            IsWow64Process2, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SYNCHRONIZE,
            PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE, QueryFullProcessImageNameW,
            WaitForSingleObject,
        },
    },
};
pub(crate) struct ProcessHandle(pub(crate) HANDLE);
impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: exclusively owned, valid handle returned by OpenProcess.
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub struct ProcessMemory {
    process: ProcessHandle,
    // Keep the validated image open with FILE_SHARE_READ only. Do not let a
    // concurrent update replace the on-disk executable during this session.
    _image: File,
    base: u64,
    policy: MemoryPolicy,
    write_enabled: bool,
}
fn os_error(context: &str) -> String {
    format!("{context}: {}", std::io::Error::last_os_error())
}
impl ProcessMemory {
    /// Only the launched PID is accepted; there is no process-name search/fallback.
    /// The caller must derive policy from a validated build contract, not Lua.
    pub fn attach(
        pid: u32,
        expected_image: &Path,
        expected_sha256: [u8; 32],
        policy: MemoryPolicy,
        allow_write: bool,
    ) -> Result<Self, String> {
        if pid == 0 || size_of::<usize>() != 8 {
            return Err("A native x64 process is required".into());
        }
        let expected = expected_image.canonicalize().map_err(|e| e.to_string())?;
        let mut image = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&expected)
            .map_err(|e| e.to_string())?;
        let size = image.metadata().map_err(|e| e.to_string())?.len();
        if size == 0 || size > 1024 * 1024 * 1024 {
            return Err("Executable size exceeds limit".into());
        }
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        let mut remaining = size;
        while remaining > 0 {
            let limit = remaining.min(buffer.len() as u64) as usize;
            image
                .read_exact(&mut buffer[..limit])
                .map_err(|e| e.to_string())?;
            hash.update(&buffer[..limit]);
            remaining -= limit as u64;
        }
        if <[u8; 32]>::from(hash.finalize()) != expected_sha256 {
            return Err("Game executable build changed".into());
        }
        let rights = PROCESS_QUERY_INFORMATION
            | PROCESS_VM_READ
            | PROCESS_SYNCHRONIZE
            | if allow_write && policy.permits_writes() {
                PROCESS_VM_WRITE | PROCESS_VM_OPERATION
            } else {
                0
            };
        // SAFETY: scalar PID/access mask; no inherited handle, no debug privilege.
        let process = unsafe { OpenProcess(rights, 0, pid) };
        if process.is_null() {
            return Err(os_error("Cannot open the launched game"));
        }
        let process = ProcessHandle(process);
        let (mut process_machine, mut native_machine) = (0, 0);
        // SAFETY: valid process handle and two correctly typed output slots.
        if unsafe { IsWow64Process2(process.0, &mut process_machine, &mut native_machine) } == 0
            || process_machine != IMAGE_FILE_MACHINE_UNKNOWN
            || native_machine != IMAGE_FILE_MACHINE_AMD64
        {
            return Err("Only native Windows AMD64 game processes are supported".into());
        }
        let mut name = vec![0u16; 32768];
        let mut length = name.len() as u32;
        // SAFETY: output buffer and length are valid, with explicit capacity.
        if unsafe { QueryFullProcessImageNameW(process.0, 0, name.as_mut_ptr(), &mut length) } == 0
        {
            return Err(os_error("Cannot identify game process"));
        }
        name.truncate(length as usize);
        let actual = std::path::PathBuf::from(std::ffi::OsString::from_wide(&name))
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if actual != expected {
            return Err("Launched process is not the selected game executable".into());
        }
        let mut module = null_mut();
        let mut needed = 0;
        // SAFETY: one valid module output slot, explicit byte length.
        if unsafe {
            K32EnumProcessModules(
                process.0,
                &mut module,
                size_of::<HANDLE>() as u32,
                &mut needed,
            )
        } == 0
            || module.is_null()
        {
            return Err(os_error("Cannot identify the game image base"));
        }
        // SAFETY: MODULEINFO is a C POD output structure; zero initialization is valid.
        let mut module_name = vec![0u16; 32768];
        // SAFETY: module obtained from this process, output buffer has stated capacity.
        let count = unsafe {
            K32GetModuleFileNameExW(
                process.0,
                module,
                module_name.as_mut_ptr(),
                module_name.len() as u32,
            )
        } as usize;
        if count == 0 || count >= module_name.len() {
            return Err("Cannot identify loaded module path".into());
        }
        let module_path =
            std::path::PathBuf::from(std::ffi::OsString::from_wide(&module_name[..count]))
                .canonicalize()
                .map_err(|e| e.to_string())?;
        if module_path != expected {
            return Err("Main module is not the selected executable".into());
        }
        // SAFETY: MODULEINFO is a C POD output structure; zero initialization is valid.
        let mut info: MODULEINFO = unsafe { zeroed() };
        // SAFETY: process/module came from Win32, output storage has exact size.
        if unsafe {
            K32GetModuleInformation(process.0, module, &mut info, size_of::<MODULEINFO>() as u32)
        } == 0
        {
            return Err(os_error("Cannot inspect game image"));
        }
        if u64::from(info.SizeOfImage) != policy.image_size() {
            return Err("Loaded game image size differs from the build contract".into());
        }
        let result = Self {
            process,
            _image: image,
            base: info.lpBaseOfDll as u64,
            policy,
            write_enabled: allow_write,
        };
        result.alive()?;
        // Match the loaded DOS header to the locked file; expected digest is
        // checked against the disk image, not represented as a full RAM hash.
        let mut disk = [0u8; 64];
        let mut reference = &result._image;
        reference
            .seek(SeekFrom::Start(0))
            .and_then(|_| reference.read_exact(&mut disk))
            .map_err(|e| e.to_string())?;
        let mut loaded = [0u8; 64];
        result.copy_read(result.base, &mut loaded)?;
        if loaded != disk || disk[..2] != *b"MZ" {
            return Err("Loaded executable header differs".into());
        }
        Ok(result)
    }
    pub fn alive(&self) -> Result<(), String> {
        // SAFETY: valid owned process handle with SYNCHRONIZE, zero timeout.
        if unsafe { WaitForSingleObject(self.process.0, 0) } != WAIT_TIMEOUT {
            return Err("Game process exited or cannot be observed".into());
        }
        Ok(())
    }
    fn checked_address(&self, rva: u64, length: usize, write: bool) -> Result<u64, String> {
        self.alive()?;
        if write && !self.write_enabled {
            return Err("Game memory-write permission denied".into());
        }
        self.policy.check(rva, length, write)?;
        let address = self
            .base
            .checked_add(rva)
            .ok_or("Loaded address overflow")?;
        self.check_pages(address, length, write)?;
        Ok(address)
    }
    fn check_pages(&self, address: u64, length: usize, write: bool) -> Result<(), String> {
        let end = address
            .checked_add(length as u64)
            .ok_or("Loaded range overflow")?;
        let mut cursor = address;
        while cursor < end {
            // SAFETY: MEMORY_BASIC_INFORMATION is a C POD output structure.
            let mut page: MEMORY_BASIC_INFORMATION = unsafe { zeroed() };
            // SAFETY: address is queried, never dereferenced locally; bounded output.
            if unsafe {
                VirtualQueryEx(
                    self.process.0,
                    cursor as *const _,
                    &mut page,
                    size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            } != size_of::<MEMORY_BASIC_INFORMATION>()
            {
                return Err(os_error("Cannot query game memory page"));
            }
            let protection = page.Protect & 0xff;
            if page.State != MEM_COMMIT
                || page.Protect & PAGE_GUARD != 0
                || ![PAGE_READONLY, PAGE_READWRITE, PAGE_WRITECOPY].contains(&protection)
                || (write && ![PAGE_READWRITE, PAGE_WRITECOPY].contains(&protection))
            {
                return Err("Inaccessible or executable game memory page".into());
            }
            let next = (page.BaseAddress as u64)
                .checked_add(page.RegionSize as u64)
                .ok_or("Page range overflow")?;
            if next <= cursor {
                return Err("Invalid game memory region".into());
            }
            cursor = next.min(end);
        }
        Ok(())
    }
    fn copy_read(&self, address: u64, bytes: &mut [u8]) -> Result<(), String> {
        let mut transferred = 0;
        // SAFETY: valid output slice; foreign address is passed to the OS, never
        // dereferenced locally. The API validates the entire foreign range.
        if unsafe {
            ReadProcessMemory(
                self.process.0,
                address as *const _,
                bytes.as_mut_ptr().cast(),
                bytes.len(),
                &mut transferred,
            )
        } == 0
            || transferred != bytes.len()
        {
            return Err(os_error("Incomplete game memory read"));
        }
        Ok(())
    }
    pub fn read(&self, rva: u64, length: usize) -> Result<Vec<u8>, String> {
        let address = self.checked_address(rva, length, false)?;
        let mut bytes = vec![0; length];
        self.copy_read(address, &mut bytes)?;
        Ok(bytes)
    }
    pub fn write(&self, rva: u64, bytes: &[u8]) -> Result<(), String> {
        let address = self.checked_address(rva, bytes.len(), true)?;
        let mut transferred = 0;
        // SAFETY: valid input slice, checked module-relative allowlist and data
        // pages; no page permission change. OS handles the foreign pointer.
        if unsafe {
            WriteProcessMemory(
                self.process.0,
                address as *const _,
                bytes.as_ptr().cast(),
                bytes.len(),
                &mut transferred,
            )
        } == 0
            || transferred != bytes.len()
        {
            return Err(os_error(
                "Incomplete game memory write; stop the script session",
            ));
        }
        Ok(())
    }
}
