//! Moves folders, and can put them back.

use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::files::{has_folder, rename};

pub(super) struct Moves {
    /// The folders that go here are deleted later.
    discarded: PathBuf,
    done: Vec<(PathBuf, PathBuf)>,
}

impl Moves {
    pub(super) fn new(discarded: &Path) -> Self {
        Self {
            discarded: discarded.to_owned(),
            done: Vec::new(),
        }
    }

    pub(super) fn go(&mut self, from: &Path, to: &Path) -> Result<()> {
        rename(from, to)?;
        self.done.push((from.to_owned(), to.to_owned()));
        Ok(())
    }

    /// Takes a folder out, if it is there.
    pub(super) fn discard(&mut self, folder: &Path) -> Result<()> {
        if has_folder(folder)? {
            let place = self.discarded.join(self.done.len().to_string());
            self.go(folder, &place)?;
        }
        Ok(())
    }

    /// Everything goes back to its place. The next time checks every folder again, so an error
    /// here does not matter.
    pub(super) fn undo(self) {
        for (from, to) in self.done.into_iter().rev() {
            let _ = rename(&to, &from);
        }
    }
}
