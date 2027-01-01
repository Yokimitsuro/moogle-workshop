//! Which files of the last release a mod needs.

use moogle_adapter_pc::has_videos;
use moogle_adapter_unreal_pak::edition_for_game;
use moogle_product_catalog::has_loose_files;
use moogle_source_download::{ReleaseFile, Releases, repository_name};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use crate::error::ImportError;
use crate::games::known_game;
use crate::limits::MAX_TOTAL_BYTES;
use crate::manifest::{LegacyManifest, download_option};

const MAX_FILES: usize = 256;

/// What must be downloaded before importing the mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseDownload {
    pub(super) version: String,
    pub(super) files: Vec<ChosenFile>,
    /// The game, when there is no list of changes and the files say where they go.
    pub(super) game: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ChosenFile {
    pub file: ReleaseFile,
    /// The name of the part that the player turns on. `None` when it is always used.
    pub option: Option<String>,
}

/// Finds the files that the `mod.yml` names. The repository at `url` must be on GitHub.
pub(crate) fn choose(
    releases: &dyn Releases,
    url: &Url,
    manifest: &LegacyManifest,
) -> Result<ReleaseDownload, ImportError> {
    let repository = repository_name(url.as_str()).ok_or(ImportError::OnlyFromGitHub)?;
    let release = releases.last(&repository)?;
    // `*.zip` does not take the files that have an option of their own.
    let (optional, always): (Vec<_>, Vec<_>) = manifest
        .download
        .iter()
        .partition(|wanted| wanted.option.is_some());
    let mut files = Vec::<ChosenFile>::new();
    for wanted in optional.into_iter().chain(always) {
        for file in release.files(&wanted.file)? {
            if files.iter().all(|chosen| chosen.file.name != file.name) {
                files.push(ChosenFile {
                    file: file.clone(),
                    option: wanted.option.clone(),
                });
            }
        }
    }
    let game = manifest.game.as_deref().and_then(known_game);
    let game = game.filter(|_| manifest.assets.is_empty());
    let chosen = ReleaseDownload {
        version: release.version,
        files,
        game: game.map(str::to_owned),
    };
    if chosen.files.len() > MAX_FILES || chosen.size() > MAX_TOTAL_BYTES {
        return Err(ImportError::TooLarge);
    }
    Ok(chosen)
}

impl ReleaseDownload {
    /// In bytes, before taking the files out of their ZIP.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.files.iter().map(|chosen| chosen.file.size).sum()
    }

    /// The name of the part and the size of each file that the player can leave out.
    pub(crate) fn parts(&self) -> impl Iterator<Item = (&str, u64)> {
        let files = self.files.iter();
        files.filter_map(|chosen| Some((chosen.option.as_deref()?, chosen.file.size)))
    }

    /// Leaves out the parts that are not in `options`. Fails when nothing is left.
    pub(crate) fn keep_parts(&mut self, options: &[String]) -> Result<(), ImportError> {
        let is_wanted = |file: &ChosenFile| match &file.option {
            Some(name) => options.contains(&download_option(name)),
            None => true,
        };
        // The other games also have the changes that need no download.
        if self.game.is_some() && !self.files.iter().any(is_wanted) {
            return Err(ImportError::NothingChosen);
        }
        self.files.retain(is_wanted);
        Ok(())
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|chosen| chosen.file.name.as_str())
    }

    /// Different for each release, and also when its author changes the files of the same one.
    pub(super) fn mark(&self) -> String {
        let files = self.files.iter().map(|chosen| {
            let digest = chosen.file.sha256.as_deref().unwrap_or_default();
            format!("{}\n{}\n{digest}\n", chosen.file.name, chosen.file.size)
        });
        let files = short_digest(&files.collect::<String>());
        format!("{}.{files}", version_mark(&self.version))
    }
}

/// How the version of a mod says from which release its files are.
#[must_use]
pub fn version_mark(version: &str) -> String {
    short_digest(version)
}

fn short_digest(text: &str) -> String {
    let digest = format!("{:x}", Sha256::digest(text));
    digest[..8].to_owned()
}

/// Whether the files of a release say where they go. In the collections only the videos do.
pub(crate) fn has_places(game: &str) -> bool {
    has_loose_files(game) || edition_for_game(game).is_some() || has_videos(game)
}
