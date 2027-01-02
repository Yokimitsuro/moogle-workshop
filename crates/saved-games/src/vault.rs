//! Changes the saves of the game, and gives the ones of the player back.

use moogle_domain::ProfileId;
use moogle_product_catalog::game_by_id;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

use crate::error::{At as _, SavesError};
use crate::files;
use crate::place::{Place, Store};

/// What is happening. It is there from before the first change until the last one.
const NOTES: &str = "playing.json";
const LOCK: &str = "lock";
const PROFILES: &str = "profiles";
const COPIES: &str = "copies";
/// The name of the profile, for the person who opens the folder.
const PROFILE_NAME: &str = "profile.txt";
/// How many copies of the saves of the player stay, for each game.
const MAX_COPIES: usize = 5;

/// A game that is open with the saves of a profile, or that was when something failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playing {
    /// Each time that the game is played has another one.
    pub session: String,
    pub profile: ProfileId,
    /// The program of the game.
    pub program: PathBuf,
    place: Place,
    /// The folder with the saves of the player.
    copy: PathBuf,
    /// What those saves have, by their name.
    saves: BTreeMap<String, String>,
}

/// The folder of the application with the saves of the profiles.
#[derive(Debug, Clone)]
pub struct Vault(PathBuf);

impl Vault {
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.0
    }

    pub fn playing(&self) -> Result<Option<Playing>, SavesError> {
        let path = self.0.join(NOTES);
        match fs::read(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            text => Ok(Some(serde_json::from_slice(&text.at(&path)?)?)),
        }
    }

    /// How long ago the saves of a profile were put in their game.
    #[must_use]
    pub fn age(&self) -> Option<Duration> {
        let notes = fs::metadata(self.0.join(NOTES)).ok()?;
        notes.modified().ok()?.elapsed().ok()
    }

    /// Puts the saves of a profile in a closed game. The first time there are none, and the game
    /// starts without saves. Returns the session, for [`Self::finish`].
    pub fn start(
        &self,
        place: &Place,
        profile: (ProfileId, &str),
        program: &Path,
    ) -> Result<String, SavesError> {
        let _lock = self.lock()?;
        if self.playing()?.is_some() {
            return Err(SavesError::Playing);
        }
        let (profile, name) = profile;
        let saves = place.saves()?;
        let copy = self.next_copy(&place.game)?;
        let mut playing = Playing {
            session: Uuid::new_v4().to_string(),
            profile,
            program: program.to_owned(),
            place: place.clone(),
            copy: copy.join(place.store.name()),
            saves: BTreeMap::new(),
        };
        for (name, path) in &saves {
            let has = files::copy(path, &playing.copy.join(name))?;
            playing.saves.insert(name.clone(), has);
        }
        let own = self.own_folder(&playing);
        fs::create_dir_all(&own).at(&own)?;
        let text = self.profile_folder(profile).join(PROFILE_NAME);
        fs::write(&text, name).at(&text)?;
        files::write_json(&self.0.join(NOTES), &playing)?;
        if let Err(error) = put_in(&playing, &own) {
            self.give_back(&playing)?;
            return Err(error);
        }
        Ok(playing.session)
    }

    /// Keeps the saves of the profile, and gives the ones of the player back. The game must be
    /// closed. With a session, it does nothing when another one is open. It can be repeated.
    pub fn finish(&self, session: Option<&str>) -> Result<(), SavesError> {
        let _lock = self.lock()?;
        match self.playing()? {
            Some(playing) if session.is_none_or(|session| session == playing.session) => {
                self.give_back(&playing)
            }
            _ => Ok(()),
        }
    }

    fn give_back(&self, playing: &Playing) -> Result<(), SavesError> {
        for (name, has) in &playing.saves {
            if files::hash(&playing.copy.join(name))?.as_ref() != Some(has) {
                return Err(SavesError::Damaged(playing.copy.clone()));
            }
        }
        let own = self.own_folder(playing);
        for (name, path) in playing.place.saves()? {
            // This one is of the player: it was not changed, or it is already back.
            let is_back = files::hash(&path)?.as_ref() == playing.saves.get(&name);
            if !is_back {
                keep(&path, &own.join(&name))?;
                if !playing.saves.contains_key(&name) {
                    files::remove(&path)?;
                }
            }
        }
        for (name, has) in &playing.saves {
            let path = playing.place.folder.join(name);
            if files::hash(&path)?.as_ref() != Some(has) {
                files::copy(&playing.copy.join(name), &path)?;
            }
        }
        files::remove(&self.0.join(NOTES))?;
        // An old copy that cannot be deleted only takes up space.
        let _ = self.forget_old_copies(&playing.place.game);
        Ok(())
    }

    /// Where the saves of a profile are while its game is closed.
    #[must_use]
    pub fn places(&self, profile: ProfileId, game: &str) -> Vec<Place> {
        let folder = self.profile_folder(profile);
        let places = Store::ALL.map(|store| Place {
            game: game.to_owned(),
            store,
            folder: folder.join(store.name()),
        });
        places.into()
    }

    /// Deletes the saves of a profile.
    pub fn forget(&self, profile: ProfileId) -> Result<(), SavesError> {
        let _lock = self.lock()?;
        if self.playing()?.is_some_and(|it| it.profile == profile) {
            return Err(SavesError::Playing);
        }
        let folder = self.profile_folder(profile);
        match fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error).at(&folder),
            _ => Ok(()),
        }
    }

    fn profile_folder(&self, profile: ProfileId) -> PathBuf {
        self.0.join(PROFILES).join(profile.to_string())
    }

    fn own_folder(&self, playing: &Playing) -> PathBuf {
        let folder = self.profile_folder(playing.profile);
        folder.join(playing.place.store.name())
    }

    /// The application and its helper never change the saves at the same time.
    fn lock(&self) -> Result<File, SavesError> {
        let path = self.0.join(LOCK);
        let lock = || {
            fs::create_dir_all(&self.0)?;
            let file = File::create(&path)?;
            file.lock()?;
            Ok(file)
        };
        lock().at(&path)
    }

    fn copies(&self, game: &str) -> Result<(PathBuf, BTreeSet<u32>), SavesError> {
        let name = game_by_id(game).map_or_else(|| game.to_owned(), |game| game.folder_name());
        let folder = self.0.join(COPIES).join(name);
        let numbers = files::names(&folder)?;
        let numbers = numbers.iter().filter_map(|name| name.parse().ok());
        Ok((folder, numbers.collect()))
    }

    fn next_copy(&self, game: &str) -> Result<PathBuf, SavesError> {
        let (folder, numbers) = self.copies(game)?;
        let last = numbers.last().copied().unwrap_or_default();
        Ok(folder.join(last.saturating_add(1).to_string()))
    }

    fn forget_old_copies(&self, game: &str) -> Result<(), SavesError> {
        let (folder, numbers) = self.copies(game)?;
        for number in numbers.iter().rev().skip(MAX_COPIES) {
            let old = folder.join(number.to_string());
            fs::remove_dir_all(&old).at(&old)?;
        }
        Ok(())
    }
}

/// The saves of the player are already in their copy.
fn put_in(playing: &Playing, own: &Path) -> Result<(), SavesError> {
    let own = playing.place.saves_in(own)?;
    let names: BTreeSet<_> = playing.saves.keys().chain(own.keys()).collect();
    for name in names {
        let path = playing.place.folder.join(name);
        match own.get(name) {
            Some(save) => files::copy(save, &path).map(|_| ())?,
            None => files::remove(&path)?,
        }
    }
    Ok(())
}

/// Saves one of the profile. The one of the time before stays next to it.
fn keep(from: &Path, to: &Path) -> Result<(), SavesError> {
    let before = files::hash(to)?;
    if before.is_some() && before == files::hash(from)? {
        return Ok(());
    }
    if before.is_some() {
        files::copy(to, &to.with_added_extension("old"))?;
    }
    files::copy(from, to).map(|_| ())
}
