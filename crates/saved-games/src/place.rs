//! Where each game keeps its saves.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::error::{At as _, SavesError};
use crate::files;

struct Game {
    id: &'static str,
    /// The folder of its collection.
    collection: &'static str,
    /// Its only file has all the slots. Some versions add a region: `KHFM_WW.png`.
    file: &'static str,
    /// Whether a profile can have its own ones.
    can_be_apart: bool,
}

const KH_1_5_2_5: &str = "KINGDOM HEARTS HD 1.5+2.5 ReMIX";
const KH_2_8: &str = "KINGDOM HEARTS HD 2.8 Final Chapter Prologue";

const GAMES: [Game; 6] = [
    Game {
        id: "kh1-final-mix",
        collection: KH_1_5_2_5,
        file: "KHFM",
        can_be_apart: true,
    },
    Game {
        id: "kh-re-chain-of-memories",
        collection: KH_1_5_2_5,
        file: "KHReCoM",
        can_be_apart: true,
    },
    Game {
        id: "kh2-final-mix",
        collection: KH_1_5_2_5,
        file: "KHIIFM",
        can_be_apart: true,
    },
    Game {
        id: "kh-birth-by-sleep-final-mix",
        collection: KH_1_5_2_5,
        file: "KHBbSFM",
        can_be_apart: true,
    },
    Game {
        id: "kh-dream-drop-distance-hd",
        collection: KH_2_8,
        file: "KH3DHD",
        can_be_apart: true,
    },
    Game {
        id: "kh-0.2-birth-by-sleep",
        collection: KH_2_8,
        file: "KH0.2BbS",
        can_be_apart: false,
    },
];

fn known(game: &str) -> Option<&'static Game> {
    GAMES.iter().find(|known| known.id == game)
}

#[must_use]
pub fn can_have_own_saves(game: &str) -> bool {
    known(game).is_some_and(|game| game.can_be_apart)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    Steam,
    Epic,
}

impl Store {
    pub(crate) const ALL: [Self; 2] = [Self::Steam, Self::Epic];

    /// The name of its folder among the ones of a profile.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Epic => "epic",
        }
    }
}

/// The folder where a game of one store keeps the saves of every account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub(crate) game: String,
    pub(crate) store: Store,
    pub(crate) folder: PathBuf,
}

/// The saves of a folder by their name, such as `1234/KHFM_WW.png`.
pub(crate) type Saves = BTreeMap<String, PathBuf>;

impl Place {
    /// `documents` are the ones that the game sees. The folder may not exist yet.
    #[must_use]
    pub fn of(documents: &Path, game: &str, store: Store) -> Option<Self> {
        let collection = known(game)?.collection;
        let folder = match store {
            Store::Steam => documents.join("My Games").join(collection).join("Steam"),
            Store::Epic => documents.join(collection).join("Epic Games Store"),
        };
        Some(Self {
            game: game.to_owned(),
            store,
            folder,
        })
    }

    /// The places of all the games. Some of them may not exist.
    #[must_use]
    pub fn all(documents: &Path) -> Vec<Self> {
        let places = GAMES
            .iter()
            .flat_map(|game| Store::ALL.map(|store| Self::of(documents, game.id, store)));
        places.flatten().collect()
    }

    #[must_use]
    pub fn game(&self) -> &str {
        &self.game
    }

    #[must_use]
    pub fn store(&self) -> Store {
        self.store
    }

    /// The file with the saves of each account.
    pub fn files(&self) -> Result<Vec<PathBuf>, SavesError> {
        Ok(self.saves()?.into_values().collect())
    }

    /// Whether the game has already saved something there.
    #[must_use]
    pub fn exists(&self) -> bool {
        self.folder.is_dir()
    }

    pub(crate) fn saves(&self) -> Result<Saves, SavesError> {
        self.saves_in(&self.folder)
    }

    /// The saves of this game in `folder`, and in the folder that each account has there.
    pub(crate) fn saves_in(&self, folder: &Path) -> Result<Saves, SavesError> {
        let mut found = Saves::new();
        for name in files::names(folder)? {
            let path = folder.join(&name);
            if self.is_save(&name) {
                add(&mut found, name, path)?;
            } else if path.is_dir() {
                for file in files::names(&path)? {
                    if self.is_save(&file) {
                        let path = path.join(&file);
                        add(&mut found, format!("{name}/{file}"), path)?;
                    }
                }
            }
        }
        Ok(found)
    }

    fn is_save(&self, name: &str) -> bool {
        let Some(game) = known(&self.game) else {
            return false;
        };
        let region = name
            .strip_prefix(game.file)
            .and_then(|rest| rest.strip_suffix(".png"));
        region.is_some_and(|region| {
            let letters = region.strip_prefix('_').unwrap_or_default();
            region.is_empty()
                || letters.len() == 2 && letters.bytes().all(|it| it.is_ascii_uppercase())
        })
    }
}

/// A link could be shared with something else, so it is not replaced.
fn add(found: &mut Saves, name: String, path: PathBuf) -> Result<(), SavesError> {
    let file = match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        file => file.at(&path)?.file_type(),
    };
    if file.is_symlink() {
        return Err(SavesError::Link(path));
    }
    if file.is_file() {
        found.insert(name, path);
    }
    Ok(())
}
