//! A file of the disk that is only one save, or one part of it.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::form::Form;
use crate::error::{At as _, EditError, Result};
use crate::lock::Accounts;

/// No save of the other games is longer.
pub(super) const LARGEST_SAVE: u64 = 0x20000;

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

impl Loose {
    pub(super) fn read(path: &Path, name: String, accounts: &Accounts) -> Result<Self> {
        if let Some((start, form)) = Form::open_kh3(path, accounts)? {
            return Ok(Self::with(path, name, start, false, form));
        }
        let data = fs::read(path).at(path)?;
        Ok(Self::new(path, name, data, accounts))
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

    /// The others need more than one file, or the folder where they are.
    pub(super) fn can_be_in_zip(&self) -> bool {
        matches!(self.form, Form::Same | Form::Turned | Form::Twice)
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
        self.form.whole(data).ok_or(EditError::NotEditable)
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
        let files = self.form.close(self.path, data);
        files.ok_or(EditError::NotEditable)
    }
}
