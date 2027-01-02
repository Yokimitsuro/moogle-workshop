//! The saves of a file or a folder, whatever console they are from.

mod compressed;
mod loose;
mod source;
mod store;
mod zipped;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::backups::{Backups, write};
use crate::bytes::put;
use crate::error::{EditError, Result};
use crate::field::{Changes, SectionView, change};
use crate::games::Summary;
use crate::kind::{Content, Kind, Problem, recognize};
use crate::names;
use source::Source;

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
}

/// Where a save is copied to.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    /// The save with this name is lost.
    Replace(String),
    /// The first number that is free.
    New,
}

/// A save on its way to another place.
#[derive(Debug, Clone)]
struct Portable {
    kind: Kind,
    data: Vec<u8>,
    preview: Option<Vec<u8>>,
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
        files.sort_by_key(|file| Kind::ALL.iter().position(|kind| file.source.is_of(*kind)));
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

    /// The kind of save that can be added without losing another one.
    #[must_use]
    pub fn new_slot(&self) -> Option<Kind> {
        let mut kinds = Kind::ALL.into_iter();
        kinds.find(|kind| self.new_name(*kind).is_ok())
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
            })
        };
        self.files.iter().filter_map(slot).collect()
    }

    /// What can be changed in a save, with what it has now.
    pub fn sections(&self, name: &str) -> Result<Vec<SectionView>> {
        let (file, kind) = self.slot(name)?;
        let data = self.source.start(file.index);
        let sections = kind.game().sections();
        Ok(sections.iter().map(|section| section.view(&data)).collect())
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

    /// Copies a save of another file here. Returns the name that it has now.
    pub fn copy_from(
        &mut self,
        other: &Self,
        name: &str,
        target: &Target,
        now: i64,
    ) -> Result<String> {
        let save = other.take(name)?;
        self.put(&save, target, now)
    }

    /// The same inside one file.
    pub fn copy_inside(&mut self, name: &str, target: &Target, now: i64) -> Result<String> {
        let save = self.take(name)?;
        self.put(&save, target, now)
    }

    /// Writes one save in a file for itself.
    pub fn export(&self, name: &str, to: &Path) -> Result<()> {
        let (file, kind) = self.slot(name)?;
        if let Some(all) = self.source.whole() {
            return write(to, all);
        }
        let data = kind.game().alone(self.whole(file, kind)?);
        write(to, &data.ok_or(EditError::NotEditable)?)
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
        // A save that was taken out of a memory card only has one of each.
        let is_alone = self.files.iter().filter(is_kh1).count() == 1;
        own.or_else(|| self.previews().next().filter(|_| is_alone))
    }

    fn take(&self, name: &str) -> Result<Portable> {
        let (file, kind) = self.slot(name)?;
        let data = self.whole(file, kind)?;
        let preview = self.preview_of(file);
        let preview = preview.map(|preview| self.source.data(preview.index));
        Ok(Portable {
            kind,
            data: kind.game().useful(&data).to_vec(),
            preview: preview.transpose()?,
        })
    }

    fn put(&mut self, save: &Portable, target: &Target, now: i64) -> Result<String> {
        match target {
            Target::Replace(name) => self.put_over(save, name, now),
            Target::New => self.put_new(save, now),
        }
    }

    fn put_over(&mut self, save: &Portable, name: &str, now: i64) -> Result<String> {
        let (file, kind) = self.slot(name)?;
        if kind != save.kind {
            return Err(EditError::OtherGame);
        }
        let (file, preview) = (file.index, self.preview_of(file).map(|it| it.index));
        let data = save.data_with(Some(&self.source.data(file)?))?;
        if let Some(preview) = preview {
            let text = save.preview_over(self.source.data(preview)?)?;
            self.source.replace(preview, &text, now)?;
        }
        self.source.replace(file, &data, now)?;
        Ok(name.to_owned())
    }

    fn put_new(&mut self, save: &Portable, now: i64) -> Result<String> {
        let name = self.new_name(save.kind)?;
        let mut data = save.data_with(None)?;
        data.resize(save.kind.game().new_length().max(data.len()), 0);
        let mut files = vec![(name.clone(), data)];
        if save.kind.kh1().is_some() {
            let other = self.previews().next().ok_or(EditError::SaveFirst)?;
            let text = save.preview_over(self.source.data(other.index)?)?;
            files.push((names::preview(&name), text));
        }
        self.source.add(&files, now)?;
        Ok(name)
    }

    /// The games have their own way to name the slots, so it is taken from what is there.
    fn new_name(&self, kind: Kind) -> Result<String> {
        let numbers = kind.game().numbers().ok_or(EditError::SaveFirst)?;
        let all = self.source.names_of_slots().ok_or(EditError::ReadOnly)?;
        let is_of_game = self.source.is_of(kind);
        let start = all.iter().find_map(|name| names::start(name));
        let start = self.source.start_of_names().or(start);
        let start = start.filter(|_| is_of_game).ok_or(EditError::SaveFirst)?;
        let numbers = numbers.map(|number| format!("{start}{number:02}"));
        // A save whose number cannot be read most likely has the first one that seems to be free.
        let hidden = all.iter().filter(|name| name.contains(names::UNKNOWN));
        let free = numbers.filter(|name| !all.contains(&name.as_str()));
        { free }.nth(hidden.count()).ok_or(EditError::Full)
    }
}

impl Portable {
    /// KH2 and Chain of Memories say the region in their first bytes, and KH2 only loads the ones of
    /// its own. In 0.2, they say whether the game saved it by itself. So they are the ones of the save
    /// that was there.
    fn data_with(&self, old: Option<&[u8]>) -> Result<Vec<u8>> {
        let game = self.kind.game();
        let new = game.header();
        let header = match old {
            Some(old) => old.get(..new.len()).ok_or(EditError::NotEditable)?,
            None => new,
        };
        let mut data = self.data.clone();
        put(&mut data, 0, header).ok_or(EditError::NotEditable)?;
        let kept = old.map_or(Some(()), |old| game.keep(&mut data, old));
        kept.ok_or(EditError::NotEditable)?;
        game.seal(&mut data).ok_or(EditError::NotEditable)?;
        Ok(data)
    }

    fn preview_over(&self, old: Vec<u8>) -> Result<Vec<u8>> {
        let mut text = old;
        let game = self.kind.kh1().ok_or(EditError::NotEditable)?;
        let taken = game.take_preview(&mut text, &self.data, self.preview.as_deref());
        taken.ok_or(EditError::NotEditable)?;
        Ok(text)
    }
}
