//! One save of PlayStation 2 that was taken out of its memory card.

use super::Inner;
use crate::bytes::{name, part, size_at, u16_at};

const ENTRY: usize = 0x200;
const BLOCK: usize = 0x400;
const FOLDER: u16 = 0x8020;
const FILE: u16 = 0x8010;
const MOST_FILES: usize = 64;

fn is(mode: u16, other: u16) -> bool {
    mode & other == other
}

/// The `.psu` files: the folder, and after each name, its bytes.
pub(super) fn psu(bytes: &[u8]) -> Option<Vec<Inner>> {
    let count = size_at(bytes, 4).filter(|count| (3..=MOST_FILES).contains(count))?;
    is(u16_at(bytes, 0)?, FOLDER).then_some(())?;
    name(part(bytes, 0x40, 0x20)?)?;
    let mut files = Vec::new();
    let mut at = ENTRY;
    for _ in 0..count {
        let entry = part(bytes, at, ENTRY)?;
        at += ENTRY;
        if is(u16_at(entry, 0)?, FILE) {
            let length = size_at(entry, 4)?;
            part(bytes, at, length)?;
            files.push(inner(&entry[0x40..0x60], at, length)?);
            at += length.next_multiple_of(BLOCK);
        }
    }
    Some(files)
}

/// The `.psv` files, that PlayStation 3 makes from its memory cards.
pub(super) fn psv(bytes: &[u8]) -> Option<Vec<Inner>> {
    const PLAYSTATION_2: usize = 2;
    const COUNT: usize = 0x64;
    const FIRST: usize = 0xA0;
    const NEXT: usize = 0x3C;
    bytes.starts_with(b"\0VSP\0\0\0\0").then_some(())?;
    (size_at(bytes, 0x3C)? == PLAYSTATION_2).then_some(())?;
    let count = size_at(bytes, COUNT).filter(|count| *count <= MOST_FILES)?;
    let mut files = Vec::new();
    // From the last one, because some of them do not say their length.
    let mut end = bytes.len();
    for index in (0..count).rev() {
        let entry = part(bytes, FIRST + index * NEXT, NEXT)?;
        let at = size_at(entry, 0x38)?;
        let length = size_at(entry, 0x10).filter(|length| *length > 0);
        let length = length.or_else(|| end.checked_sub(at))?;
        part(bytes, at, length)?;
        files.push(inner(&entry[0x18..0x38], at, length)?);
        end = at;
    }
    files.reverse();
    Some(files)
}

fn inner(text: &[u8], at: usize, length: usize) -> Option<Inner> {
    let end = at.checked_add(length)?;
    Some(Inner::whole(name(text)?, None, at..end))
}
