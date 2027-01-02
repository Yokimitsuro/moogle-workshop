//! The saves of 0.2: a hundred places in a row, after the settings. The first one is for what the
//! game saves by itself. A computer has all of it locked inside a picture, and a console does not.

use std::ops::Range;

use super::{Inner, png};
use crate::games::kh02;
use crate::lock::{Accounts, KH02, Lock, TAIL};

const START: &[u8] = b"SAVE";
const FIRST: usize = 0xB0;
const COUNT: usize = 100;
pub(super) const LENGTH: usize = FIRST + COUNT * kh02::LENGTH;
/// The places do not have a name, so they get one that is like the ones of the other games.
const NAME: &str = "KH0.2-";

#[derive(Debug)]
pub(super) struct Numbered(Option<Picture>);

#[derive(Debug)]
struct Picture {
    bytes: Vec<u8>,
    place: Range<usize>,
    lock: Lock,
}

fn locked_place(bytes: &[u8]) -> Option<Range<usize>> {
    png::find(bytes).filter(|place| place.len() == LENGTH + TAIL)
}

/// Whether only the account of a player can open it.
pub(super) fn is_locked(bytes: &[u8]) -> bool {
    locked_place(bytes).is_some()
}

impl Numbered {
    /// Leaves only the saves, already open.
    pub(super) fn find(bytes: &mut Vec<u8>, accounts: &Accounts) -> Option<(Self, Vec<Inner>)> {
        let picture = match locked_place(bytes) {
            Some(place) => {
                let lock = Lock::find(&KH02, &bytes[place.clone()], accounts)?;
                let saves = lock.open(&bytes[place.clone()])?;
                let bytes = std::mem::replace(bytes, saves);
                Some(Picture { bytes, place, lock })
            }
            None => None,
        };
        (bytes.len() == LENGTH && bytes.starts_with(START)).then_some(())?;
        let is_used = |place: &Range<usize>| kh02::is_used(&bytes[place.clone()]);
        let files = (0..COUNT).map(|index| (index, place(index)));
        let files = files
            .filter(|(_, place)| is_used(place))
            .map(|(index, place)| Inner::whole(&format!("{NAME}{index:02}"), None, place));
        let files = files.collect();
        Some((Self(picture), files))
    }

    pub(super) fn finish(self, saves: Vec<u8>) -> Vec<u8> {
        let Some(mut picture) = self.0 else {
            return saves;
        };
        let closed = picture.lock.close(&saves);
        picture.bytes[picture.place.clone()].copy_from_slice(&closed);
        png::check(&mut picture.bytes, &picture.place);
        picture.bytes
    }
}

fn place(index: usize) -> Range<usize> {
    let start = FIRST + index * kh02::LENGTH;
    start..start + kh02::LENGTH
}

/// The place for a save with this name.
pub(super) fn place_of(name: &str) -> Option<Range<usize>> {
    let index = name.strip_prefix(NAME)?.parse().ok()?;
    (index < COUNT).then(|| place(index))
}
