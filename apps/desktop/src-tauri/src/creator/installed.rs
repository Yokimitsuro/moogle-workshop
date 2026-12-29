//! The files of the installed game, to tell the player which ones it does not have.

use moogle_adapter_pc::{BuildEvent, KnownFiles, PcAdapter};
use moogle_domain::InstallationId;
use moogle_mod_creator::{GameFiles, Progress};
use serde::Serialize;
use std::path::Path;

/// Whether the files of the mod were compared with the ones of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Compared {
    Yes,
    No,
    NotNeeded,
}

pub(super) enum Installed {
    Collection(Box<PcAdapter>),
    /// It could not be read, or the player does not have it.
    Missing,
    /// The mods of this game are new files, so there is nothing to compare.
    NotNeeded,
}

impl Installed {
    pub(super) fn open(game: &str, root: Option<&Path>, progress: Progress<'_>) -> Self {
        if moogle_adapter_pc::edition_for_game(game).is_none() {
            return Self::NotNeeded;
        }
        let Some(root) = root else {
            return Self::Missing;
        };
        let id = InstallationId::new();
        PcAdapter::open(game, root, "dt", id, &mut |event| {
            progress("reading-game", event.completed, event.total)
        })
        .map_or(Self::Missing, |adapter| Self::Collection(Box::new(adapter)))
    }

    pub(super) const fn compared(&self) -> Compared {
        match self {
            Self::Collection(_) => Compared::Yes,
            Self::Missing => Compared::No,
            Self::NotNeeded => Compared::NotNeeded,
        }
    }

    pub(super) fn with_files<T>(&self, work: impl FnOnce(Option<&dyn GameFiles>) -> T) -> T {
        match self {
            Self::Collection(adapter) => work(Some(&Collection(adapter.known_files()))),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_collections_are_compared() {
        let folder = tempfile::tempdir().unwrap();
        let compared = |game, root| Installed::open(game, root, &|_, _, _| true).compared();
        assert_eq!(compared("kh2-final-mix", None), Compared::No);
        assert_eq!(compared("kh2-final-mix", Some(folder.path())), Compared::No);
        assert_eq!(compared("kh3-remind", None), Compared::NotNeeded);
        assert_eq!(compared("kh-coded", None), Compared::NotNeeded);
    }
}
