//! The program file of a game.

use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

const MAX_BYTES: u64 = 1024 * 1024 * 1024;
/// Other programs can read the file, but they cannot change or delete it.
const SHARE_READ: u32 = 1;
pub(crate) const HEADER_BYTES: usize = 64;

/// While this is open, nobody can replace the program.
pub(crate) struct Image(File);

impl Image {
    pub(crate) fn open(path: &Path, sha256: [u8; 32]) -> Result<Self, String> {
        let mut file = OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ)
            .open(path)
            .map_err(|error| error.to_string())?;
        let size = file.metadata().map_err(|error| error.to_string())?.len();
        if size == 0 || size > MAX_BYTES {
            return Err("Executable size exceeds limit".into());
        }
        let mut hash = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        let mut remaining = size;
        while remaining > 0 {
            let limit = remaining.min(buffer.len() as u64) as usize;
            file.read_exact(&mut buffer[..limit])
                .map_err(|error| error.to_string())?;
            hash.update(&buffer[..limit]);
            remaining -= limit as u64;
        }
        if <[u8; 32]>::from(hash.finalize()) != sha256 {
            return Err("Game executable build changed".into());
        }
        Ok(Self(file))
    }

    /// The first bytes. The program in memory must start with the same ones.
    pub(crate) fn header(&self) -> Result<[u8; HEADER_BYTES], String> {
        let mut header = [0; HEADER_BYTES];
        let mut file = &self.0;
        file.seek(SeekFrom::Start(0))
            .and_then(|_| file.read_exact(&mut header))
            .map_err(|error| error.to_string())?;
        Ok(header)
    }
}
