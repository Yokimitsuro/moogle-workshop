//! On a computer, the saves of a game are inside its picture.

use std::ops::Range;

use crate::bytes::{crc32, part};

const START: &[u8] = b"\x89PNG\r\n\x1a\n";
const SAVES: &[u8] = b"sqEX";

/// The part of the picture with the saves.
pub(super) fn find(bytes: &[u8]) -> Option<Range<usize>> {
    let mut at = START.len();
    bytes.starts_with(START).then_some(())?;
    loop {
        let length = part(bytes, at, 4)?.try_into().ok()?;
        let length = usize::try_from(u32::from_be_bytes(length)).ok()?;
        let name = part(bytes, at + 4, 4)?;
        let data = part(bytes, at + 8, length)?;
        if name == SAVES {
            // A file that is cut does not have its check.
            part(bytes, at + 8 + length, 4)?;
            return Some(at + 8..at + 8 + data.len());
        }
        at += 12 + length;
    }
}

/// Every part of a PNG ends with a check.
pub(super) fn check(bytes: &mut [u8], saves: &Range<usize>) {
    let crc = crc32(&[SAVES, &bytes[saves.clone()]]);
    bytes[saves.end..saves.end + 4].copy_from_slice(&crc.to_be_bytes());
}
