//! On the Microsoft Store, the list of a game is not inside a picture. Its MD5 goes before it.

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use md5::{Digest as _, Md5};
use std::io::{Read as _, Write as _};

use super::table::Table;
use crate::bytes::{part, put, size_at};
use crate::error::{EditError, Result};

pub(super) const SUM: usize = 16;
/// The one of KH1 is compressed, and always this long.
const PACKED: usize = 0x100_0000;
const PACKED_START: usize = 32;
/// No list is longer.
const LONGEST: u64 = 0x200_0000;

#[derive(Debug)]
pub(super) struct Store {
    is_packed: bool,
}

impl Store {
    pub(super) fn has_length(length: usize) -> bool {
        let list = length.checked_sub(SUM);
        length == PACKED || list.is_some_and(Table::is_list_of_store)
    }

    /// Leaves the list in sight, after the room of its MD5.
    pub(super) fn open(bytes: &mut Vec<u8>) -> Option<Self> {
        Self::has_length(bytes.len()).then_some(())?;
        (Md5::digest(&bytes[SUM..])[..] == bytes[..SUM]).then_some(())?;
        let is_packed = bytes.len() == PACKED;
        if is_packed {
            let packed = part(bytes, PACKED_START, size_at(bytes, SUM)?)?;
            let mut list = vec![0; SUM];
            let unpacked = ZlibDecoder::new(packed).take(LONGEST);
            { unpacked }.read_to_end(&mut list).ok()?;
            *bytes = list;
        }
        Some(Self { is_packed })
    }

    pub(super) fn close(&self, bytes: &mut Vec<u8>) -> Result<()> {
        if self.is_packed {
            *bytes = pack(&bytes[SUM..]).ok_or(EditError::TooLarge)?;
        }
        let sum = Md5::digest(&bytes[SUM..]);
        bytes[..SUM].copy_from_slice(&sum);
        Ok(())
    }
}

fn pack(list: &[u8]) -> Option<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(vec![0; PACKED_START], Compression::default());
    encoder.write_all(list).ok()?;
    let mut packed = encoder.finish().ok()?;
    let length = u32::try_from(packed.len() - PACKED_START).ok()?;
    put(&mut packed, SUM, &length.to_le_bytes())?;
    (packed.len() <= PACKED).then_some(())?;
    packed.resize(PACKED, 0);
    Some(packed)
}
