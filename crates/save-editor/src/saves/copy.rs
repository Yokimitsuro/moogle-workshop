//! Takes a save to another place.

use serde::Deserialize;

use super::{Found, SaveFile};
use crate::bytes::put;
use crate::error::{EditError, Result};
use crate::kind::{Content, Kind};
use crate::names;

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

impl SaveFile {
    /// The kind of save that can be added without losing another one.
    #[must_use]
    pub fn new_slot(&self) -> Option<Kind> {
        let mut kinds = Kind::ALL.into_iter();
        kinds.find(|kind| self.new_name(*kind).is_ok())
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
        let old = self.source.data(file)?;
        let data = save.data_with(Some(&old), Some(&old))?;
        if let Some(preview) = preview {
            let text = save.preview_over(self.source.data(preview)?)?;
            self.source.replace(preview, &text, now)?;
        }
        self.source.replace(file, &data, now)?;
        Ok(name.to_owned())
    }

    fn put_new(&mut self, save: &Portable, now: i64) -> Result<String> {
        let name = self.new_name(save.kind)?;
        let is_same = |file: &&Found| file.content == Content::Slot(save.kind);
        let other = self.files.iter().find(is_same);
        let other = other.map(|file| self.source.data(file.index)).transpose()?;
        let mut data = save.data_with(None, other.as_deref())?;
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
    /// that was there. `other` is any save of the same place.
    fn data_with(&self, old: Option<&[u8]>, other: Option<&[u8]>) -> Result<Vec<u8>> {
        let game = self.kind.game();
        let new = game.header();
        let header = match old {
            Some(old) => old.get(..new.len()).ok_or(EditError::NotEditable)?,
            None => new,
        };
        let mut data = self.data.clone();
        let named = other.map_or(Some(()), |other| game.use_letters_of(&mut data, other));
        named.ok_or(EditError::NotEditable)?;
        put(&mut data, 0, header).ok_or(EditError::NotEditable)?;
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
