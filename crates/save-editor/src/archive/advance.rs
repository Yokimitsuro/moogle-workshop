//! What the cartridge of Chain of Memories keeps, as any emulator of Game Boy Advance writes it: two
//! saves of Sora, two of Riku, and a list that says what each one has.

use std::ops::Range;

use super::Inner;
use crate::bytes::{part, put, u16_at};
use crate::games::com::{Com, ENTRY, RIKU, SORA, check};

const TITLE: &[u8] = b"KHCOM_BACKUP_VER";
const TITLE_AT: usize = 0x10;
/// What the check of the list covers.
const LIST: Range<usize> = 0..0x50;
const LIST_CHECK: usize = 0x28;
const FIRST_ENTRY: usize = 0x30;

const LENGTHS: Range<usize> = 0x8000..0x4_0000;
const FIRST_SAVE: usize = 0x1EC0;
/// In the order of the list, with the place of each one.
const SAVES: [(&str, &Com, usize); 4] = [
    ("SORA-01", &SORA, 0x2F20),
    ("SORA-02", &SORA, 0x4D48),
    ("RIKU-01", &RIKU, FIRST_SAVE),
    ("RIKU-02", &RIKU, 0x26F0),
];

/// The game has room for two copies of everything. The second one only changes when it was like the
/// first one.
#[derive(Debug)]
pub(super) struct Advance {
    /// Where the first one is, and where the second one starts.
    copies: Vec<(Range<usize>, usize)>,
}

/// From its first bytes.
pub(super) fn can_be(start: &[u8], length: u64) -> bool {
    let is_length = usize::try_from(length).is_ok_and(|length| LENGTHS.contains(&length));
    is_length && part(start, TITLE_AT, TITLE.len()) == Some(TITLE)
}

/// The check of the list starts where the title does, as the ones of the saves.
fn list_check(bytes: &[u8]) -> Option<u16> {
    Some(check(bytes.get(LIST)?, LIST_CHECK))
}

/// Where the list is again, if it is.
fn second_list(bytes: &[u8]) -> Option<(Range<usize>, usize)> {
    let list = TITLE_AT..LIST.end;
    let first = bytes.get(list.clone())?;
    let mut others = bytes.get(list.end..FIRST_SAVE)?.windows(list.len());
    let second = others.position(|other| other == first)?;
    Some((list.clone(), list.end + second))
}

impl Advance {
    pub(super) fn find(bytes: &[u8]) -> Option<(Self, Vec<Inner>)> {
        let is_title = can_be(bytes, bytes.len() as u64);
        if !is_title || u16_at(bytes, LIST_CHECK) != list_check(bytes) {
            return None;
        }
        let mut copies: Vec<_> = second_list(bytes).into_iter().collect();
        let mut files = Vec::new();
        for (index, (name, game, start)) in SAVES.into_iter().enumerate() {
            let save = start..start + game.save;
            let data = bytes.get(save.clone())?;
            if !game.is_used(data) {
                continue;
            }
            if bytes.get(save.end..save.end + game.save) == Some(data) {
                copies.push((save.clone(), save.end));
            }
            let entry = FIRST_ENTRY + index * ENTRY;
            files.push(Inner {
                name: name.to_owned(),
                modified: None,
                parts: vec![save, entry..entry + ENTRY],
            });
        }
        Some((Self { copies }, files))
    }

    pub(super) fn finish(self, bytes: &mut [u8]) -> Option<()> {
        let check = list_check(bytes)?;
        put(bytes, LIST_CHECK, &check.to_le_bytes())?;
        for (first, second) in self.copies {
            bytes.copy_within(first, second);
        }
        Some(())
    }
}
