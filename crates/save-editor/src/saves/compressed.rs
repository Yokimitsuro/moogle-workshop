//! The saves of KH III on a Nintendo Switch 2: how long the save is, and the save compressed.

use flate2::Compression;
use flate2::read::{ZlibDecoder, ZlibEncoder};
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use super::loose::has_length_of_kh3;
use crate::bytes::u32_at;

const LENGTH: usize = 4;
/// How the compressed part starts.
const START: u8 = 0x78;

/// The length that the save has to have, from the first bytes of a file.
fn length(start: &[u8]) -> Option<u64> {
    let length = u32_at(start, 0).map(u64::from);
    length.filter(|length| has_length_of_kh3(*length) && start.get(LENGTH) == Some(&START))
}

/// Opens at most this many bytes.
fn open(mut file: impl Read, most: u64) -> Option<Vec<u8>> {
    let mut start = [0; LENGTH + 1];
    file.read_exact(&mut start).ok()?;
    let length = length(&start)?.min(most);
    let mut save = Vec::new();
    let compressed = Cursor::new([START]).chain(file);
    let decoder = ZlibDecoder::new(compressed).take(length);
    { decoder }.read_to_end(&mut save).ok()?;
    (save.len() as u64 == length).then_some(save)
}

pub(super) fn is_one(path: &Path) -> bool {
    open_start(path, 1).is_some()
}

/// Only the first bytes of the save, without reading the rest of the file.
pub(super) fn open_start(path: &Path, most: u64) -> Option<Vec<u8>> {
    open(File::open(path).ok()?, most)
}

pub(super) fn open_all(bytes: &[u8]) -> Option<Vec<u8>> {
    open(bytes, u64::MAX)
}

pub(super) fn close(save: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = u32::try_from(save.len()).ok()?.to_le_bytes().to_vec();
    let mut encoder = ZlibEncoder::new(save, Compression::default());
    encoder.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}
