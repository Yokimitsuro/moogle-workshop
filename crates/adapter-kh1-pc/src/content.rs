//! Reads the files of the mods and checks their size and digest.

use moogle_adapter_api::ContentProvider;
use moogle_domain::{ContentRef, Digest};
use moogle_formats_pc_package::BaseReplacement;
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::progress::{BuildEvent, Observer, check};

pub(super) struct PayloadWriter<'a, 'b> {
    pub(super) file: &'a mut dyn Write,
    pub(super) expected: u64,
    pub(super) written: u64,
    pub(super) hash: Sha256,
    pub(super) observer: &'a mut Observer<'b>,
}

/// Copies one file of a mod and checks its size and digest.
pub(crate) fn copy_verified_content(
    provider: &dyn ContentProvider,
    content: &ContentRef,
    output: &mut dyn Write,
    observer: &mut Observer<'_>,
) -> Result<()> {
    let mut writer = PayloadWriter {
        file: output,
        expected: content.size,
        written: 0,
        hash: Sha256::new(),
        observer,
    };
    if let Err(error) = provider.copy_to(content, &mut writer) {
        check(
            writer.observer,
            "reading-mod",
            writer.written,
            writer.expected,
        )?;
        return Err(error.into());
    }
    if writer.written != writer.expected
        || Digest::new(writer.hash.finalize().into()) != content.digest
    {
        return Err(Error::Changed);
    }
    Ok(())
}

/// Reads one file of a mod into memory. `invalid_size` names the error of a size
/// that does not fit in memory.
pub(crate) fn read_verified_content(
    provider: &dyn ContentProvider,
    content: &ContentRef,
    invalid_size: &'static str,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(
        usize::try_from(content.size).map_err(|_| Error::Invalid(invalid_size))?,
    );
    copy_verified_content(provider, content, &mut bytes, observer)?;
    Ok(bytes)
}

/// Copies one file of a mod to `path`, a new file.
pub(crate) fn stage_content(
    provider: &dyn ContentProvider,
    content: &ContentRef,
    path: PathBuf,
    observer: &mut Observer<'_>,
) -> Result<BaseReplacement> {
    let mut file = File::create_new(&path)?;
    copy_verified_content(provider, content, &mut file, observer)?;
    file.sync_all()?;
    Ok(BaseReplacement {
        path,
        size: content.size,
        sha256: *content.digest.as_bytes(),
    })
}

impl Write for PayloadWriter<'_, '_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() as u64 > self.expected - self.written {
            return Err(std::io::Error::other("mod content exceeds declared size"));
        }
        if !(self.observer)(BuildEvent {
            phase: "reading-mod",
            completed: self.written,
            total: self.expected,
        }) {
            return Err(std::io::Error::other("mod content copy cancelled"));
        }
        self.file.write_all(bytes)?;
        self.hash.update(bytes);
        self.written += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}
