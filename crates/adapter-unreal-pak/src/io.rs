//! Copies and reads files, and says how much is done.

use moogle_adapter_api::{AdapterError, BuildEvent, ContentProvider, Observer};
use moogle_domain::{ContentRef, Digest};
use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use crate::error::{Error, Result};

pub(crate) fn check(
    observer: &mut Observer<'_>,
    phase: &'static str,
    completed: u64,
    total: u64,
) -> Result<()> {
    let event = BuildEvent {
        phase,
        completed,
        total,
    };
    observer(event).then_some(()).ok_or(Error::Cancelled)
}

/// Every folder up to `relative` must be a real one, not a link.
pub(crate) fn check_folders(root: &Path, relative: &Path) -> Result<()> {
    let mut current = root.to_owned();
    for component in relative.components() {
        current.push(component);
        let metadata = fs::symlink_metadata(&current)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(Error::Invalid("PAK directory is not a regular directory"));
        }
    }
    Ok(())
}

pub(crate) fn hash(
    path: &Path,
    phase: &'static str,
    observer: &mut Observer<'_>,
) -> Result<Digest> {
    let mut file = File::open(path)?;
    let total = file.metadata()?.len();
    let mut completed = 0_u64;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 256 * 1024];
    loop {
        check(observer, phase, completed, total)?;
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok(Digest::new(digest.finalize().into()));
        }
        digest.update(&buffer[..count]);
        completed += count as u64;
    }
}

struct PakWriter<'a> {
    output: &'a mut dyn Write,
    observer: &'a mut Observer<'a>,
    expected: u64,
    copied: u64,
    digest: Sha256,
}

impl Write for PakWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let next = self.copied.saturating_add(bytes.len() as u64);
        if next > self.expected {
            return Err(std::io::Error::other("PAK exceeds declared size"));
        }
        check(self.observer, "copying-pak", self.copied, self.expected)
            .map_err(std::io::Error::other)?;
        self.output.write_all(bytes)?;
        self.digest.update(bytes);
        self.copied = next;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.output.flush()
    }
}

/// Copies a file of a mod, and checks its size and digest.
pub(crate) fn copy_file(
    provider: &dyn ContentProvider,
    content: &ContentRef,
    output: &mut dyn Write,
    observer: &mut Observer<'_>,
) -> Result<()> {
    let mut writer = PakWriter {
        output,
        observer,
        expected: content.size,
        copied: 0,
        digest: Sha256::new(),
    };
    provider
        .copy_to(content, &mut writer)
        .map_err(|error| match error {
            AdapterError::Cancelled => Error::Cancelled,
            other => Error::Io(std::io::Error::other(other.to_string())),
        })?;
    let digest = Digest::new(writer.digest.finalize().into());
    if writer.copied != content.size || digest != content.digest {
        return Err(Error::Changed);
    }
    check(writer.observer, "copying-pak", writer.copied, content.size)
}
