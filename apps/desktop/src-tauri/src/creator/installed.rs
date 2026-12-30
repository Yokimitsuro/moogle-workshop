//! The files of the installed game, to tell the player which ones it does not have.

use moogle_adapter_pc::{BuildEvent, KnownFiles, PcAdapter};
use moogle_adapter_ports::{MelodyFiles, Password};
use moogle_domain::InstallationId;
use moogle_mod_creator::{GameFiles, Progress};
use moogle_product_catalog::MELODY;
use serde::Serialize;
use std::path::Path;

use super::extraction::text_of_melody;

/// Whether the files of the mod were compared with the ones of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Compared {
    Yes,
    No,
    NotNeeded,
}

/// Where the game is, if it is installed, and its key.
#[derive(Clone, Copy, Default)]
pub(crate) struct Place<'a> {
    pub(crate) root: Option<&'a Path>,
    pub(crate) key: Option<&'a str>,
}

pub(crate) enum Installed {
    Collection(Box<PcAdapter>),
    Melody(MelodyFiles),
    /// It could not be read, or the player does not have it.
    Missing,
    /// The mods of this game are new files, so there is nothing to compare.
    NotNeeded,
}

impl Installed {
    /// It fails when the key is not the one of the game.
    pub(crate) fn open(
        game: &str,
        place: Place<'_>,
        progress: Progress<'_>,
    ) -> Result<Self, String> {
        if game != MELODY && moogle_adapter_pc::edition_for_game(game).is_none() {
            return Ok(Self::NotNeeded);
        }
        let Some(root) = place.root else {
            return Ok(Self::Missing);
        };
        if game == MELODY {
            let password = place.key.map(Password::parse).transpose();
            let password = password.map_err(|error| error.to_string())?;
            let files = MelodyFiles::open(root, password);
            return files
                .map(Self::Melody)
                .map_err(|error| text_of_melody(&error));
        }
        let id = InstallationId::new();
        let adapter = PcAdapter::open(game, root, "dt", id, &mut |event| {
            progress("reading-game", event.completed, event.total)
        });
        Ok(adapter.map_or(Self::Missing, |adapter| Self::Collection(Box::new(adapter))))
    }

    pub(crate) const fn compared(&self) -> Compared {
        match self {
            Self::Collection(_) | Self::Melody(_) => Compared::Yes,
            Self::Missing => Compared::No,
            Self::NotNeeded => Compared::NotNeeded,
        }
    }

    pub(crate) fn with_files<T>(&self, work: impl FnOnce(Option<&dyn GameFiles>) -> T) -> T {
        match self {
            Self::Collection(adapter) => work(Some(&Collection(adapter.known_files()))),
            Self::Melody(files) => work(Some(&Melody(files))),
            Self::Missing | Self::NotNeeded => work(None),
        }
    }
}

struct Collection<'a>(KnownFiles<'a>);

impl GameFiles for Collection<'_> {
    fn find(&self, path: &str) -> Option<String> {
        self.0.find(path)
    }

    fn compare(&self, files: &[(&str, &Path)], progress: Progress<'_>) -> Option<Vec<bool>> {
        let observer = &mut |event: BuildEvent| progress(event.phase, event.completed, event.total);
        self.0.compare(files, observer).ok()
    }
}

struct Melody<'a>(&'a MelodyFiles);

impl GameFiles for Melody<'_> {
    fn find(&self, path: &str) -> Option<String> {
        self.0.find(path)
    }

    fn compare(&self, files: &[(&str, &Path)], progress: Progress<'_>) -> Option<Vec<bool>> {
        let total = files.len() as u64;
        let files = files.iter().zip(0..);
        files
            .map(|((path, file), done)| {
                // A file that cannot be read is told later, when the mod is made.
                let is_same = || self.0.is_same(path, file).unwrap_or(false);
                progress("comparing", done, total).then(is_same)
            })
            .collect()
    }

    fn encode(&self, path: &str, contents: Vec<u8>) -> Result<Vec<u8>, String> {
        let contents = self.0.for_the_game(path, contents);
        contents.map_err(|error| text_of_melody(&error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_collections_are_compared() {
        let folder = tempfile::tempdir().unwrap();
        let compared = |game, root| {
            let place = Place { root, key: None };
            let installed = Installed::open(game, place, &|_, _, _| true);
            installed.unwrap().compared()
        };
        assert_eq!(compared("kh2-final-mix", None), Compared::No);
        assert_eq!(compared("kh2-final-mix", Some(folder.path())), Compared::No);
        assert_eq!(compared("kh3-remind", None), Compared::NotNeeded);
        assert_eq!(compared("kh-coded", None), Compared::NotNeeded);
    }
}
