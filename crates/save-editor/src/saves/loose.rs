//! A file of the disk that is only one save, or one part of it.

use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::compressed;
use crate::error::{At as _, EditError, Result};
use crate::games::ds::Ds;
use crate::games::{kh3, melody, recom};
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
    form: Form,
    /// What it has now, when it is not what the disk has.
    change: Option<Vec<u8>>,
    pub(super) modified: Option<i64>,
}

/// What the disk has, when it is not the save as the editor uses it.
#[derive(Debug)]
enum Form {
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

impl Form {
    /// The save, and how it was.
    fn open(data: Vec<u8>, accounts: &Accounts) -> (Vec<u8>, Self) {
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
}

pub(super) fn has_length_of_kh3(length: u64) -> bool {
    let lengths = kh3::SHORTEST..=kh3::LENGTH + LARGEST_END;
    usize::try_from(length).is_ok_and(|length| lengths.contains(&length))
}

pub(super) fn is_of_kh3(path: &Path, length: u64) -> bool {
    has_length_of_kh3(length) || compressed::is_one(path)
}

/// It has a whole number of blocks, and then its end.
fn is_locked(length: u64) -> bool {
    let blocks = length.checked_sub(TAIL as u64);
    blocks.is_some_and(|blocks| blocks.is_multiple_of(16))
}

impl Loose {
    pub(super) fn read(path: &Path, name: String, accounts: &Accounts) -> Result<Self> {
        let length = fs::metadata(path).at(path)?.len();
        if let Some(start) = compressed::open_start(path, kh3::START as u64) {
            return Ok(Self::with(path, name, start, false, Form::Compressed));
        }
        if !has_length_of_kh3(length) {
            let data = fs::read(path).at(path)?;
            return Ok(Self::new(path, name, data, accounts));
        }
        let mut start = Vec::new();
        let file = File::open(path).at(path)?;
        let first = file.take(kh3::START as u64);
        { first }.read_to_end(&mut start).at(path)?;
        let mut form = Form::Same;
        if !start.starts_with(kh3::MARK) && is_locked(length) {
            let found = Lock::find(&KH3, &start, accounts);
            let found = found.ok_or(EditError::OtherAccount)?;
            start = found.open_start(&start);
            form = Form::Locked(found);
        }
        Ok(Self::with(path, name, start, false, form))
    }

    pub(super) fn new(path: &Path, name: String, data: Vec<u8>, accounts: &Accounts) -> Self {
        let (data, form) = Form::open(data, accounts);
        Self::with(path, name, data, true, form)
    }

    fn with(path: &Path, name: String, start: Vec<u8>, is_whole: bool, form: Form) -> Self {
        let date = fs::metadata(path).and_then(|file| file.modified()).ok();
        let date = date.and_then(|date| date.duration_since(UNIX_EPOCH).ok());
        Self {
            path: path.to_owned(),
            name,
            start,
            is_whole,
            form,
            change: None,
            modified: date.and_then(|date| i64::try_from(date.as_secs()).ok()),
        }
    }

    pub(super) fn is_closed(&self) -> bool {
        matches!(self.form, Form::Closed)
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
        match &self.form {
            Form::Locked(lock) => lock.open(&data).ok_or(EditError::NotEditable),
            Form::Compressed => compressed::open_all(&data).ok_or(EditError::NotEditable),
            _ => Ok(data),
        }
    }

    /// A console expects the same length as before. Only Melody of Memory has the one that it needs.
    pub(super) fn replace(&mut self, data: &[u8]) -> Result<()> {
        if matches!(self.form, Form::Melody(_)) {
            self.start = data.to_vec();
            self.change = Some(data.to_vec());
            return Ok(());
        }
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

    /// What goes to the disk. Nothing when it did not change.
    pub(super) fn finish(self) -> Result<Vec<(PathBuf, Vec<u8>)>> {
        let Some(data) = self.change else {
            return Ok(Vec::new());
        };
        let data = match self.form {
            Form::Same | Form::Closed => Some(data),
            Form::Locked(lock) => Some(lock.close(&data)),
            Form::Compressed => compressed::close(&data),
            Form::Turned => recom::to_playstation_3(&data),
            Form::Twice => Some(data.repeat(2)),
            Form::Melody(cover) => {
                let files = cover.files(&self.path, &data);
                return files.ok_or(EditError::NotEditable);
            }
        };
        let data = data.ok_or(EditError::NotEditable)?;
        Ok(vec![(self.path, data)])
    }
}
