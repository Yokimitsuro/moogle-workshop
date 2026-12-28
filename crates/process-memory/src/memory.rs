//! The memory of a running game.

use std::mem::{size_of, zeroed};
use std::path::Path;
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_READONLY, PAGE_READWRITE,
    PAGE_WRITECOPY, VirtualQueryEx,
};

use crate::image::{HEADER_BYTES, Image};
use crate::policy::MemoryPolicy;
use crate::process::{ProcessHandle, os_error};

pub struct ProcessMemory {
    process: ProcessHandle,
    _image: Image,
    base: u64,
    policy: MemoryPolicy,
    write_enabled: bool,
}

impl ProcessMemory {
    /// Connects to the game that was just started. It must be this exact program, and the
    /// policy must be the one of its version.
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
        let expected = expected_image
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let image = Image::open(&expected, expected_sha256)?;
        let header = image.header()?;
        let process = ProcessHandle::open(pid, allow_write && policy.permits_writes())?;
        process.check_x86_64()?;
        if process.path()? != expected {
            return Err("Launched process is not the selected game executable".into());
        }
        let module = process.main_module()?;
        if process.module_path(&module)? != expected {
            return Err("Main module is not the selected executable".into());
        }
        if module.size != policy.image_size() {
            return Err("Loaded game image size differs from the build contract".into());
        }
        let memory = Self {
            process,
            _image: image,
            base: module.base,
            policy,
            write_enabled: allow_write,
        };
        memory.alive()?;
        let mut loaded = [0; HEADER_BYTES];
        memory.copy_read(memory.base, &mut loaded)?;
        if loaded != header || !header.starts_with(b"MZ") {
            return Err("Loaded executable header differs".into());
        }
        Ok(memory)
    }

    /// Fails when the game has been closed.
    pub fn alive(&self) -> Result<(), String> {
        if !self.process.is_running() {
            return Err("Game process exited or cannot be observed".into());
        }
        Ok(())
    }

    /// The place in memory, if the policy and Windows allow to use it.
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

    /// Only data can be used, never code.
    fn check_pages(&self, address: u64, length: usize, write: bool) -> Result<(), String> {
        let end = address
            .checked_add(length as u64)
            .ok_or("Loaded range overflow")?;
        let mut cursor = address;
        while cursor < end {
            // SAFETY: zeros are a valid value for this structure of numbers and pointers.
            let mut page: MEMORY_BASIC_INFORMATION = unsafe { zeroed() };
            // SAFETY: Windows only looks at the address, and the output has the size given.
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
        // SAFETY: `bytes` has the size that is given. The address is of the game, and
        // Windows checks it.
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
        // SAFETY: `bytes` has the size that is given. The address is of the game and it is
        // allowed, and Windows checks it.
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
