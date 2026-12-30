//! The games that can have a mod, and what is known about their files.

use moogle_product_catalog::{CODED_PORT, DAYS_PORT, MELODY};

use std::path::Path;

use crate::Progress;
use crate::error::{Error, Result};

/// The files of the game that the person has installed.
pub trait GameFiles {
    /// The path with the capital letters of the game, or `None` when it does not have the file.
    fn find(&self, path: &str) -> Option<String>;

    /// Whether each file has the same contents as the one of the game with that path. Nothing if
    /// the person cancels.
    fn compare(&self, files: &[(&str, &Path)], progress: Progress<'_>) -> Option<Vec<bool>>;

    /// The contents of a file of the mod, as the game needs them.
    fn encode(&self, _path: &str, contents: Vec<u8>) -> std::result::Result<Vec<u8>, String> {
        Ok(contents)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The HD collections, with their files inside packages.
    Collection,
    /// The mods are PAK files.
    Unreal,
    /// The mods are loose files.
    Port,
}

pub(crate) struct Game {
    pub(crate) id: &'static str,
    /// The folder where the application extracts the game.
    pub(crate) folder: String,
    pub(crate) kind: Kind,
    pub(crate) edition: &'static str,
}

pub(crate) fn find(id: &str) -> Result<Game> {
    let known = moogle_product_catalog::game_by_id(id).ok_or(Error::UnknownGame)?;
    let editions = [
        (Kind::Collection, moogle_adapter_pc::edition_for_game(id)),
        (
            Kind::Unreal,
            moogle_adapter_unreal_pak::edition_for_game(id),
        ),
        (Kind::Port, moogle_adapter_ports::edition_for_game(id)),
    ];
    let (kind, edition) = editions
        .into_iter()
        .find_map(|(kind, edition)| Some((kind, edition?)))
        .ok_or(Error::UnknownGame)?;
    Ok(Game {
        id: known.id,
        folder: known.folder_name(),
        kind,
        edition,
    })
}

impl Game {
    pub(crate) fn is_days(&self) -> bool {
        self.id == DAYS_PORT
    }

    pub(crate) fn is_coded(&self) -> bool {
        self.id == CODED_PORT
    }

    /// Its files are encrypted, so they are not copied as they are.
    pub(crate) fn is_melody(&self) -> bool {
        self.id == MELODY
    }
}
