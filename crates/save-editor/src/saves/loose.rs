//! A file of the disk that is only one save, or one part of it.

use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::error::{At as _, EditError, Result};
use crate::games::kh3;
use crate::lock::{Accounts, KH3, Lock, TAIL};

/// No save of the other games is longer.
pub(super) const LARGEST_SAVE: u64 = 0x20000;
/// What can go after the save.
const LARGEST_END: usize = 0x10000;

#[derive(Debug)]
pub(super) struct Loose {
    path: PathBuf,
    /// From the folder that the player chose.
    pub(super) name: String,
    /// The one of KH III is so long that the rest of it is only read when it is needed.
    pub(super) start: Vec<u8>,
    is_whole: bool,
    lock: Option<Lock>,
    /// What it has now, when it is not what the disk has.
    change: Option<Vec<u8>>,
    pub(super) modified: Option<i64>,
}

pub(super) fn is_of_kh3(length: u64) -> bool {
    let lengths = kh3::SHORTEST..=kh3::LENGTH + LARGEST_END;
    usize::try_from(length).is_ok_and(|length| lengths.contains(&length))
}

/// It has a whole number of blocks, and then its end.
fn is_locked(length: u64) -> bool {
    let blocks = length.checked_sub(TAIL as u64);
    blocks.is_some_and(|blocks| blocks.is_multiple_of(16))
}

impl Loose {
    pub(super) fn read(path: &Path, name: String, accounts: &Accounts) -> Result<Self> {
        let length = fs::metadata(path).at(path)?.len();
        if !is_of_kh3(length) {
            return Ok(Self::new(path, name, fs::read(path).at(path)?));
        }
        let mut start = Vec::new();
        let file = File::open(path).at(path)?;
        let first = file.take(kh3::START as u64);
        { first }.read_to_end(&mut start).at(path)?;
        let mut lock = None;
        if !start.starts_with(kh3::MARK) && is_locked(length) {
            let found = Lock::find(&KH3, &start, accounts);
            let found = found.ok_or(EditError::OtherAccount)?;
            start = found.open_start(&start);
            lock = Some(found);
        }
        Ok(Self {
            is_whole: false,
            lock,
            ..Self::new(path, name, start)
        })
    }

    pub(super) fn new(path: &Path, name: String, data: Vec<u8>) -> Self {
        let date = fs::metadata(path).and_then(|file| file.modified()).ok();
        let date = date.and_then(|date| date.duration_since(UNIX_EPOCH).ok());
        Self {
            path: path.to_owned(),
            name,
            start: data,
            is_whole: true,
            lock: None,
            change: None,
            modified: date.and_then(|date| i64::try_from(date.as_secs()).ok()),
        }
    }

    pub(super) fn is_large(&self) -> bool {
        !self.is_whole
    }

    pub(super) fn data(&self) -> Result<Vec<u8>> {
        if let Some(data) = &self.change {
            return Ok(data.clone());
        }
        if self.is_whole {
            return Ok(self.start.clone());
        }
        let data = fs::read(&self.path).at(&self.path)?;
        match &self.lock {
            Some(lock) => lock.open(&data).ok_or(EditError::NotEditable),
            None => Ok(data),
        }
    }

    /// A console expects the same length as before.
    pub(super) fn replace(&mut self, data: &[u8]) -> Result<()> {
        let mut now = self.data()?;
        let (start, end) = now
            .split_at_mut_checked(data.len())
            .ok_or(EditError::TooLarge)?;
        start.copy_from_slice(data);
        end.fill(0);
        self.start = now[..self.start.len()].to_vec();
        self.change = Some(now);
        Ok(())
    }

    /// Only when it changed, with what goes to the disk.
    pub(super) fn finish(self) -> Option<(PathBuf, Vec<u8>)> {
        let data = self.change?;
        let data = match self.lock {
            Some(lock) => lock.close(&data),
            None => data,
        };
        Some((self.path, data))
    }
}
