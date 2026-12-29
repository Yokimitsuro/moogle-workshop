//! What goes into a new mod.

use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use crate::Progress;
use crate::details::{About, ModDetails};
use crate::error::{Error, Result};
use crate::game::{self, Game, GameFiles, Kind};
use crate::icon::{self, Picture};
use crate::place::{ModFile, Placed};
use crate::review::{FolderReview, describe, read};

const MAX_TOTAL: u64 = 16 * 1024 * 1024 * 1024;

/// The mod, already checked. Its files are still in the folder of the person.
pub(crate) struct Contents<'a> {
    root: &'a Path,
    pub(crate) game: Game,
    pub(crate) about: About,
    pub(crate) picture: Option<Picture>,
    pub(crate) placed: Placed,
    size: u64,
}

impl<'a> Contents<'a> {
    pub(crate) fn read(
        root: &'a Path,
        game: &str,
        installed: Option<&dyn GameFiles>,
        details: &ModDetails,
        progress: Progress<'_>,
    ) -> Result<Self> {
        let game = game::find(game)?;
        let about = details.check(game.id)?;
        let picture = details.icon.as_deref().map(icon::read).transpose()?;
        let placed = read(root, &game, installed, progress)?;
        if placed.files.is_empty() {
            return Err(Error::NoFiles);
        }
        let size = placed.files.iter().map(|file| file.size).sum();
        if size > MAX_TOTAL {
            return Err(Error::TooLarge);
        }
        Ok(Self {
            root,
            game,
            about,
            picture,
            placed,
            size,
        })
    }

    pub(crate) fn review(&self) -> FolderReview {
        describe(self.root, &self.game, &self.placed)
    }

    pub(crate) fn copier<'b>(&'b self, progress: Progress<'b>) -> Copier<'b> {
        Copier {
            contents: self,
            paks: BTreeSet::new(),
            done: 0,
            progress,
        }
    }
}

/// Copies the files one by one, and tells how much is done.
pub(crate) struct Copier<'a> {
    contents: &'a Contents<'a>,
    paks: BTreeSet<String>,
    done: u64,
    progress: Progress<'a>,
}

impl Copier<'_> {
    /// Returns the size and the digest of what was written.
    pub(crate) fn copy(&mut self, file: &ModFile, output: &mut dyn Write) -> Result<(u64, String)> {
        let unreadable = |error| Error::Unreadable(file.source.clone(), error);
        let source = self.contents.root.join(&file.source);
        let mut input = File::open(source).map_err(unreadable)?;
        let mut hasher = Sha256::new();
        let mut size = 0;
        let mut buffer = vec![0; 256 * 1024];
        loop {
            if !(self.progress)("packing", self.done, self.contents.size) {
                return Err(Error::Cancelled);
            }
            let count = input.read(&mut buffer).map_err(unreadable)?;
            if count == 0 {
                break;
            }
            output.write_all(&buffer[..count])?;
            hasher.update(&buffer[..count]);
            size += count as u64;
            self.done += count as u64;
        }
        let sha256 = format!("{:x}", hasher.finalize());
        // The game would load it only once.
        if self.contents.game.kind == Kind::Unreal && !self.paks.insert(sha256.clone()) {
            return Err(Error::SamePak(file.source.clone()));
        }
        Ok((size, sha256))
    }
}
