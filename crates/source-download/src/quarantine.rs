//! The folder of the downloaded files. Nothing there has been checked yet.

use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

use crate::error::DownloadError;
use crate::kind::SourceKind;
use crate::review::ReviewedSource;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantinedSource {
    pub path: PathBuf,
    pub sha256: String,
    pub size: u64,
    pub kind: SourceKind,
    /// The same file was already there.
    pub reused: bool,
}

/// Saves a file with its digest as the name. It never replaces another one.
pub(crate) fn store(
    mut reader: impl Read,
    source: &ReviewedSource,
    folder: &Path,
    total: Option<u64>,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<QuarantinedSource, DownloadError> {
    let limit = source.kind.max_bytes();
    fs::create_dir_all(folder)?;
    let mut temporary = NamedTempFile::new_in(folder)?;
    let mut hasher = Sha256::new();
    let mut size = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        size = size.saturating_add(read as u64);
        if size > limit {
            return Err(DownloadError::TooLarge { limit });
        }
        hasher.update(&buffer[..read]);
        temporary.write_all(&buffer[..read])?;
        progress(size, total);
    }
    temporary.flush()?;
    temporary.as_file().sync_all()?;

    let sha256 = format!("{:x}", hasher.finalize());
    let path = folder.join(format!("{sha256}.{}", source.kind.extension()));
    let reused = match temporary.persist_noclobber(&path) {
        Ok(_) => false,
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => true,
        Err(error) => return Err(DownloadError::Io(error.error)),
    };
    Ok(QuarantinedSource {
        path,
        sha256,
        size,
        kind: source.kind,
        reused,
    })
}
