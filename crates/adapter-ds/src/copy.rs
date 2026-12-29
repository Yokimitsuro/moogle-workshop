//! Writes the copy of the ROM.

use moogle_adapter_api::{AdapterError, BuildEvent, ContentProvider, Observer};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

use crate::changes::{Changes, Layout};
use crate::error::{Error, Result};
use crate::rom::{CAPACITY, Place, Rom, USED};

const BUFFER: usize = 1024 * 1024;
/// The checksum of the header covers everything before it.
const CHECKSUM: usize = 0x15e;

/// `output` is a new and empty file.
pub(crate) fn write(
    rom: &Rom,
    changes: &Changes<'_>,
    layout: &Layout,
    content: &dyn ContentProvider,
    output: &mut File,
    observer: &mut Observer<'_>,
) -> Result<()> {
    copy_original(rom, output, observer)?;
    let total = changes.len() as u64;
    for (done, (file, change)) in changes.iter().enumerate() {
        report(observer, "installing-mods", done as u64, total)?;
        let place = layout.places[file];
        output.seek(SeekFrom::Start(place.start.into()))?;
        let mut writer = Limited {
            output: &mut *output,
            left: u64::from(place.size()),
        };
        content
            .copy_to(change, &mut writer)
            .map_err(|error| match error {
                AdapterError::Cancelled => Error::Cancelled,
                AdapterError::Io(error) => Error::Io(error),
                AdapterError::Other(reason) => Error::Content(reason),
            })?;
        if writer.left != 0 {
            return Err(Error::Content("a file is shorter than expected".into()));
        }
        let entry = u64::from(rom.places_start) + *file as u64 * 8;
        output.seek(SeekFrom::Start(entry))?;
        output.write_all(&entry_of(place))?;
    }
    write_header(rom, layout, output)?;
    output.sync_all()?;
    report(observer, "installing-mods", total, total)
}

fn copy_original(rom: &Rom, output: &mut File, observer: &mut Observer<'_>) -> Result<()> {
    let mut input = File::open(rom.path())?;
    let mut buffer = vec![0; BUFFER];
    let mut copied = 0;
    loop {
        report(observer, "copying-game", copied, rom.size)?;
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        output.write_all(&buffer[..count])?;
        copied += count as u64;
    }
    if copied != rom.size {
        return Err(Error::Damaged("it changed while it was being copied"));
    }
    Ok(())
}

fn write_header(rom: &Rom, layout: &Layout, output: &mut File) -> Result<()> {
    let mut header = rom.header;
    header[CAPACITY] = layout.capacity;
    header[USED..USED + 4].copy_from_slice(&layout.end.to_le_bytes());
    let checksum = checksum(&header[..CHECKSUM]);
    header[CHECKSUM..CHECKSUM + 2].copy_from_slice(&checksum.to_le_bytes());
    output.seek(SeekFrom::Start(0))?;
    output.write_all(&header)?;
    Ok(())
}

fn entry_of(place: Place) -> [u8; 8] {
    let mut entry = [0; 8];
    entry[..4].copy_from_slice(&place.start.to_le_bytes());
    entry[4..].copy_from_slice(&place.end.to_le_bytes());
    entry
}

/// The CRC-16 that the console uses.
pub(crate) fn checksum(bytes: &[u8]) -> u16 {
    let mut sum = u16::MAX;
    for byte in bytes {
        sum ^= u16::from(*byte);
        for _ in 0..8 {
            let has_carry = sum & 1 != 0;
            sum >>= 1;
            if has_carry {
                sum ^= 0xa001;
            }
        }
    }
    sum
}

fn report(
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

/// It never writes on the file that comes next.
struct Limited<'a> {
    output: &'a mut File,
    left: u64,
}

impl Write for Limited<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let left = self.left.checked_sub(bytes.len() as u64);
        self.left = left.ok_or_else(|| std::io::Error::other("a file is longer than expected"))?;
        self.output.write_all(bytes)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.output.flush()
    }
}
