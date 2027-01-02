//! How the disk has a save, when it is not as the editor uses it: locked, compressed, twice…

use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use super::compressed;
use crate::error::{At as _, EditError, Result};
use crate::games::ds::Ds;
use crate::games::{kh3, melody, recom};
use crate::lock::{Accounts, KH3, Lock, TAIL};

/// What can go after the save.
const LARGEST_END: usize = 0x10000;

#[derive(Debug)]
pub(super) enum Form {
    Same,
    /// The one of KH III on a computer.
    Locked(Lock),
    /// The one of KH III on a Nintendo Switch 2.
    Compressed,
    /// The one of Re:Chain of Memories on PlayStation 3.
    Turned,
    Melody(melody::Cover),
    /// Two copies of a save of Nintendo DS.
    Twice,
    /// It seems to be one of someone else.
    Closed,
}

pub(super) fn has_length_of_kh3(length: u64) -> bool {
    let lengths = kh3::SHORTEST..=kh3::LONGEST + LARGEST_END;
    usize::try_from(length).is_ok_and(|length| lengths.contains(&length))
}

pub(super) fn is_of_kh3(path: &Path, length: u64) -> bool {
    has_length_of_kh3(length) || compressed::is_one(path)
}

/// It has a whole number of blocks, and then its end.
fn can_be_locked(length: u64) -> bool {
    let blocks = length.checked_sub(TAIL as u64);
    blocks.is_some_and(|blocks| blocks.is_multiple_of(16))
}

impl Form {
    /// The save, and how it was.
    pub(super) fn open(data: Vec<u8>, accounts: &Accounts) -> (Vec<u8>, Self) {
        if let Some(save) = recom::from_playstation_3(&data) {
            return (save, Self::Turned);
        }
        if let Some((_, save)) = Ds::of_pair(&data) {
            return (save.to_vec(), Self::Twice);
        }
        match melody::Cover::open(&data, accounts) {
            Some((save, cover)) => (save, Self::Melody(cover)),
            None if melody::is_locked(&data) => (data, Self::Closed),
            None => (data, Self::Same),
        }
    }

    /// The same for a save of KH III. It is so long that only its start is read. None when the file
    /// is not one.
    pub(super) fn open_kh3(path: &Path, accounts: &Accounts) -> Result<Option<(Vec<u8>, Self)>> {
        const START: u64 = kh3::START as u64;
        if let Some(start) = compressed::open_start(path, START) {
            return Ok(Some((start, Self::Compressed)));
        }
        let length = fs::metadata(path).at(path)?.len();
        if !has_length_of_kh3(length) {
            return Ok(None);
        }
        let mut start = Vec::new();
        let first = File::open(path).at(path)?.take(START);
        { first }.read_to_end(&mut start).at(path)?;
        if start.starts_with(kh3::MARK) || !can_be_locked(length) {
            return Ok(Some((start, Self::Same)));
        }
        let lock = Lock::find(&KH3, &start, accounts).ok_or(EditError::OtherAccount)?;
        Ok(Some((lock.open_start(&start), Self::Locked(lock))))
    }

    /// The whole save of KH III, from all that the file has.
    pub(super) fn whole(&self, data: Vec<u8>) -> Option<Vec<u8>> {
        match self {
            Self::Locked(lock) => lock.open(&data),
            Self::Compressed => compressed::open_all(&data),
            _ => Some(data),
        }
    }

    /// The files of the disk with this save. Only Melody of Memory has several.
    pub(super) fn close(self, path: PathBuf, save: Vec<u8>) -> Option<Vec<(PathBuf, Vec<u8>)>> {
        let data = match self {
            Self::Same | Self::Closed => save,
            Self::Locked(lock) => lock.close(&save),
            Self::Compressed => compressed::close(&save)?,
            Self::Turned => recom::to_playstation_3(&save)?,
            Self::Twice => save.repeat(2),
            Self::Melody(cover) => return cover.files(&path, &save),
        };
        Some(vec![(path, data)])
    }
}
