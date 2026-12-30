//! Writes a PAK file, without compression nor encryption. The games load it like theirs.

use sha1::{Digest as _, Sha1};
use std::io::{Read, Seek, Write};

use crate::entry::Entry;
use crate::error::{Error, Result};
use crate::{MAGIC, MOUNT, VERSION};

pub struct PakWriter<W> {
    output: W,
    place: u64,
    entries: Vec<Entry>,
}

impl<W: Write> PakWriter<W> {
    pub fn new(output: W) -> Self {
        Self {
            output,
            place: 0,
            entries: Vec::new(),
        }
    }

    /// Adds a file. Its path begins in the folder of the game. `progress` is as in `Pak::read`.
    pub fn add<R: Read + Seek>(
        &mut self,
        path: &str,
        input: &mut R,
        progress: &mut dyn FnMut(u64) -> bool,
    ) -> Result<()> {
        // The digest goes before the contents, so the file is read twice.
        let (size, sha1) = copy(input, &mut std::io::sink(), &mut |_| progress(0))?;
        let entry = Entry {
            path: path.to_owned(),
            size,
            offset: self.place,
            stored: size,
            method: 0,
            sha1,
            blocks: Vec::new(),
            block_size: 0,
            is_encrypted: false,
        };
        let mut header = Vec::new();
        entry.write(0, &mut header);
        self.output.write_all(&header)?;
        input.rewind()?;
        if copy(input, &mut self.output, progress)? != (size, sha1) {
            return Err(Error::Changed);
        }
        self.place += header.len() as u64 + size;
        self.entries.push(entry);
        Ok(())
    }

    pub fn finish(mut self) -> Result<W> {
        let mut index = Vec::new();
        write_text(MOUNT, &mut index);
        let count = u32::try_from(self.entries.len()).map_err(|_| Error::Damaged("files"))?;
        index.extend(count.to_le_bytes());
        for entry in &self.entries {
            write_text(&entry.path, &mut index);
            entry.write(entry.offset, &mut index);
        }
        self.output.write_all(&index)?;
        let mut footer = vec![0];
        footer.extend(MAGIC.to_le_bytes());
        footer.extend(VERSION.to_le_bytes());
        footer.extend(self.place.to_le_bytes());
        footer.extend((index.len() as u64).to_le_bytes());
        footer.extend(Sha1::digest(&index));
        self.output.write_all(&footer)?;
        self.output.flush()?;
        Ok(self.output)
    }
}

/// Returns the size and the digest of what was copied.
fn copy(
    input: &mut impl Read,
    output: &mut impl Write,
    progress: &mut dyn FnMut(u64) -> bool,
) -> Result<(u64, [u8; 20])> {
    let mut hasher = Sha1::new();
    let mut size = 0;
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            return Ok((size, hasher.finalize().into()));
        }
        output.write_all(&buffer[..count])?;
        hasher.update(&buffer[..count]);
        size += count as u64;
        if !progress(count as u64) {
            return Err(Error::Cancelled);
        }
    }
}

/// The lengths of Unreal count the zero at the end, and are negative for UTF-16.
pub(crate) fn write_text(text: &str, output: &mut Vec<u8>) {
    if text.is_ascii() {
        output.extend((text.len() as i32 + 1).to_le_bytes());
        output.extend(text.as_bytes());
        output.push(0);
    } else {
        let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
        output.extend((-(units.len() as i32)).to_le_bytes());
        output.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    }
}
