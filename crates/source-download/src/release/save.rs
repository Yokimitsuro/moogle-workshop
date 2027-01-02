//! Saves a whole file of a release.

use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

use super::{ReleaseError, ReleaseFile, Releases, RemoteFile};

/// What a power cut can leave without writing, at the end of a file.
const UNSURE: u64 = 16 * 1024 * 1024;

/// Downloads a whole file to `output`. If it is there from another time, only the rest is
/// downloaded. `received` gets the size of each part, also of the one that was there.
pub fn save_file(
    source: &dyn Releases,
    file: &ReleaseFile,
    output: &Path,
    pause: Duration,
    received: &dyn Fn(u64),
) -> Result<(), ReleaseError> {
    let mut saved = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(output)?;
    let length = saved.metadata()?.len();
    if length > file.size {
        saved.set_len(0)?;
    } else if file.sha256.is_none() {
        // Nothing would say that its end is not right.
        saved.set_len(length.saturating_sub(UNSURE))?;
    }
    let mut digest = Sha256::new();
    let done = copy(&mut saved, &mut digest, &mut io::sink(), received)?;
    let total = std::thread::scope(|scope| {
        let mut remote = RemoteFile::new(source, file, pause, received);
        remote.seek(SeekFrom::Start(done))?;
        remote.download_ahead(scope, std::iter::once(done..file.size));
        copy(&mut remote, &mut digest, &mut saved, &|_| ()).map(|count| done + count)
    })?;
    saved.sync_all()?;
    let digest = format!("{:x}", digest.finalize());
    if total != file.size || file.sha256.as_ref().is_some_and(|good| *good != digest) {
        discard(saved, output)?;
        return Err(ReleaseError::Damaged);
    }
    Ok(())
}

/// The next time, it starts from the beginning.
fn discard(file: File, path: &Path) -> io::Result<()> {
    drop(file);
    std::fs::remove_file(path)
}

fn copy(
    input: &mut dyn Read,
    digest: &mut Sha256,
    output: &mut dyn Write,
    received: &dyn Fn(u64),
) -> Result<u64, ReleaseError> {
    let mut buffer = vec![0; 256 * 1024];
    let mut total = 0;
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            return Ok(total);
        }
        digest.update(&buffer[..count]);
        output.write_all(&buffer[..count])?;
        received(count as u64);
        total += count as u64;
    }
}
