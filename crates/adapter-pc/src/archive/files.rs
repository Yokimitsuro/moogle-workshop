//! Temporary files and bounded reads.

use moogle_adapter_api::Observer;
use moogle_formats_bar::{Selector as BarSelector, read_entry_bounded};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::progress::{check, stop_check};

pub(super) fn next_archive_path(
    temporary: &Path,
    sequence: &mut u64,
    suffix: &str,
) -> Result<PathBuf> {
    let current = *sequence;
    *sequence = sequence
        .checked_add(1)
        .ok_or(Error::Invalid("nested archive sequence"))?;
    Ok(temporary.join(format!("nested-archive-{current}-{suffix}")))
}

pub(super) fn write_new_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

pub(super) fn read_archive_entry(
    path: &Path,
    selector: BarSelector,
    maximum: usize,
    phase: &'static str,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut input = File::open(path)?;
    let input_length = input.metadata()?.len();
    let stop = stop_check(observer, phase, 0, 1);
    read_entry_bounded(&mut input, input_length, selector, maximum, &stop).map_err(Into::into)
}

pub(super) fn read_file_bounded(
    path: &Path,
    maximum: usize,
    phase: &'static str,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut input = File::open(path)?;
    let length = usize::try_from(input.metadata()?.len())
        .map_err(|_| Error::Invalid("nested archive size"))?;
    if length > maximum {
        return Err(Error::Unsupported(
            "nested archive exceeds the safe limit".into(),
        ));
    }
    let mut output = Vec::with_capacity(length);
    let mut buffer = [0_u8; 64 * 1024];
    while output.len() < length {
        check(observer, phase, output.len() as u64, length as u64)?;
        let size = (length - output.len()).min(buffer.len());
        input.read_exact(&mut buffer[..size])?;
        output.extend_from_slice(&buffer[..size]);
    }
    check(observer, phase, length as u64, length as u64)?;
    Ok(output)
}
