//! The saves of a file or a folder, whatever console they are from.

mod compressed;
mod copy;
mod form;
mod loose;
mod source;
mod store;
mod zipped;

use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::backups::{Backups, hash, write};
use crate::error::{EditError, Result};
use crate::field::{Changes, SectionView, change};
use crate::games::Summary;
use crate::kind::{Content, Kind, Problem, recognize};
use crate::names;
use source::Source;

pub use copy::Target;

/// A save that the player can see in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Slot {
    /// Its name inside the file. It is different for each one.
    pub name: String,
    /// The number that the game shows.
    pub number: Option<u16>,
    /// The game in the catalog of the application.
    pub game: &'static str,
    /// It can only be copied over one of the same kind.
    pub kind: Kind,
    pub problem: Option<Problem>,
    pub summary: Summary,
    /// Unix time, in seconds.
    pub modified: Option<i64>,
    /// It changes with the save.
    pub mark: String,
}

#[derive(Debug)]
pub struct SaveFile {
    path: PathBuf,
    source: Source,
    files: Vec<Found>,
}

/// A file with something of a save, by its place in the source.
#[derive(Debug, Clone)]
struct Found {
    index: usize,
    name: String,
    content: Content,
}

impl SaveFile {
    /// A file, or a folder such as the one of a save of PlayStation 3.
    pub fn open(path: &Path) -> Result<Self> {
        let source = Source::open(path)?;
        let files = (0..source.len()).filter_map(|index| {
            let content = recognize(&source.start(index))?;
            let name = source.name(index).to_owned();
            Some(Found {
                index,
                name,
                content,
            })
        });
        let mut file = Self {
            path: path.to_owned(),
            files: files.collect(),
            source,
        };
        file.files.sort_by_cached_key(|file| {
            let number = names::number_of_file(&file.name);
            (number, file.name.clone())
        });
        // A game on a computer has its file before the first save.
        if file.source.names_of_slots().is_none() && file.slots().is_empty() {
            if file.source.is_closed() {
                return Err(EditError::OtherAccount);
            }
            return Err(EditError::NoSaves(path.to_owned()));
        }
        Ok(file)
    }

    /// What the player chose can have several games, such as the copy of a Nintendo Switch.
    pub fn open_all(path: &Path) -> Result<Vec<Self>> {
        let lists = if path.is_dir() {
            source::lists(path)?
        } else if zipped::is_zip(path) {
            zipped::lists(path)?
        } else {
            Vec::new()
        };
        // There are more pictures like these, such as the one of the videos that the player saw.
        let mut files = Vec::new();
        let mut is_locked = false;
        for list in &lists {
            match Self::open(list) {
                Ok(file) => files.push(file),
                Err(EditError::OtherAccount) => is_locked = true,
                Err(_) => {}
            }
        }
        if files.is_empty() && is_locked {
            return Err(EditError::OtherAccount);
        }
        if files.is_empty() {
            return Self::open(path).map(|file| vec![file]);
        }
        files.sort_by_key(|file| {
            let place = Kind::ALL.iter().position(|kind| file.source.is_of(*kind));
            place.unwrap_or(Kind::ALL.len())
        });
        Ok(files)
    }

    /// The game in the catalog of the application, when the file can only be of one.
    #[must_use]
    pub fn game(&self) -> Option<&'static str> {
        let mut kinds = Kind::ALL.into_iter();
        let kind = kinds.find(|kind| self.source.is_of(*kind));
        kind.map(|kind| kind.game().id())
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The ones that cannot be changed can still be copied to another file.
    #[must_use]
    pub fn is_read_only(&self) -> bool {
        self.source.is_read_only()
    }

    #[must_use]
    pub fn slots(&self) -> Vec<Slot> {
        let slot = |file: &Found| {
            let (kind, problem) = match file.content {
                Content::Slot(kind) => (kind, None),
                Content::Bad(kind, problem) => (kind, Some(problem)),
                Content::Kh1Preview => return None,
            };
            let (game, start) = (kind.game(), self.source.start(file.index));
            let mut summary = Summary::default();
            if problem.is_none() {
                summary = game.summary(&start);
                if let (Some(preview), Some(game)) = (self.preview_of(file), kind.kh1()) {
                    let frames = names::frames(&file.name);
                    game.read_preview(&mut summary, &self.source.start(preview.index), frames);
                }
            }
            let number = names::number(&file.name).or_else(|| names::number_of_file(&file.name));
            let date = game.date(&start);
            Some(Slot {
                name: file.name.clone(),
                number: number.map(|number| game.shown(number)),
                game: game.id(),
                kind,
                problem,
                summary,
                modified: date.or_else(|| self.source.modified(file.index)),
                mark: hash(&start),
            })
        };
        self.files.iter().filter_map(slot).collect()
    }

    /// Whether a save is the one that the player saw. The game can have saved in its place, or the
    /// file can be another one now.
    pub fn expect(&self, name: &str, mark: &str) -> Result<()> {
        let mut files = self.files.iter();
        let file = files.find(|file| file.name == name);
        let file = file.ok_or(EditError::NoSlot)?;
        let is_same = hash(&self.source.start(file.index)) == mark;
        is_same.then_some(()).ok_or(EditError::Different)
    }

    /// What can be changed in a save, with what it has now.
    pub fn sections(&self, name: &str) -> Result<Vec<SectionView>> {
        let (file, kind) = self.slot(name)?;
        let data = self.source.start(file.index);
        let sections = kind.game().sections();
        let sections = sections.iter().map(|section| section.view(&data));
        Ok(sections.filter(|it| !it.fields.is_empty()).collect())
    }

    /// `now` is the date that the game shows for the save, in Unix seconds.
    pub fn change(&mut self, name: &str, changes: &Changes, now: i64) -> Result<()> {
        let (file, kind) = self.slot(name)?;
        let file = file.clone();
        let mut data = self.whole(&file, kind)?;
        change(&kind.game().sections(), &mut data, changes)?;
        let sealed = kind.game().seal(&mut data);
        sealed.ok_or(EditError::NotEditable)?;
        let preview = self.preview_of(&file).map(|preview| preview.index);
        if let (Some(preview), Some(game)) = (preview, kind.kh1()) {
            let mut text = self.source.data(preview)?;
            let updated = game.update_preview(&mut text, &data);
            updated.ok_or(EditError::NotEditable)?;
            self.source.replace(preview, &text, now)?;
        }
        self.source.replace(file.index, &data, now)
    }

    /// Writes one save in a file for itself. What another file had is kept first.
    pub fn export(&self, name: &str, to: &Path, backups: &Backups) -> Result<()> {
        // The one of the game has more saves, or it is locked with the account of the player.
        let old = to.canonicalize();
        if old.is_ok_and(|old| old.starts_with(self.real_path())) {
            return Err(EditError::OwnPlace);
        }
        let (file, kind) = self.slot(name)?;
        let data = match self.source.whole() {
            Some(all) => all.to_vec(),
            None => {
                let data = kind.game().alone(self.whole(file, kind)?);
                data.ok_or(EditError::NotEditable)?
            }
        };
        if to.exists() {
            return backups.replace(to, &[(to.to_owned(), data)]);
        }
        write(to, &data)
    }

    /// The one of the disk, also when it is inside a `.zip`.
    fn real_path(&self) -> PathBuf {
        let path = zipped::split(&self.path).map_or(self.path(), |(zip, _)| zip);
        path.canonicalize().unwrap_or_else(|_| path.to_owned())
    }

    /// Writes the changes. What was there before is kept first.
    pub fn save(self, backups: &Backups) -> Result<()> {
        backups.replace(&self.path, &self.source.finish()?)
    }

    fn slot(&self, name: &str) -> Result<(&Found, Kind)> {
        let mut files = self.files.iter();
        let file = files.find(|file| file.name == name);
        match file.map(|file| (file, file.content)) {
            Some((file, Content::Slot(kind))) => Ok((file, kind)),
            Some(_) => Err(EditError::NotEditable),
            None => Err(EditError::NoSlot),
        }
    }

    /// A long one is only looked at completely when it is going to be used.
    fn whole(&self, file: &Found, kind: Kind) -> Result<Vec<u8>> {
        let data = self.source.data(file.index)?;
        let is_complete = kind.game().is_complete(&data);
        is_complete.then_some(data).ok_or(EditError::NotEditable)
    }

    /// The small files of KH1.
    fn previews(&self) -> impl Iterator<Item = &Found> {
        let files = self.files.iter();
        files.filter(|file| file.content == Content::Kh1Preview)
    }

    fn preview_of(&self, file: &Found) -> Option<&Found> {
        let is_kh1 =
            |file: &&Found| matches!(file.content, Content::Slot(kind) if kind.kh1().is_some());
        if !is_kh1(&file) {
            return None;
        }
        let mut previews = self.previews();
        let own = previews.find(|preview| names::go_together(&file.name, &preview.name));
        let own = own.or_else(|| self.preview_of_hidden(file, &is_kh1));
        // A save that was taken out of a memory card only has one of each.
        let is_alone = self.files.iter().filter(is_kh1).count() == 1;
        own.or_else(|| self.previews().next().filter(|_| is_alone))
    }

    /// The only small file without a slot is the one of the slot whose number cannot be read.
    fn preview_of_hidden(&self, file: &Found, is_slot: &dyn Fn(&&Found) -> bool) -> Option<&Found> {
        if !file.name.contains(names::UNKNOWN) {
            return None;
        }
        let has_slot = |preview: &&Found| {
            let mut slots = self.files.iter().filter(is_slot);
            slots.any(|slot| names::go_together(&slot.name, &preview.name))
        };
        let mut free = self.previews().filter(|preview| !has_slot(preview));
        free.next().filter(|_| free.next().is_none())
    }
}
