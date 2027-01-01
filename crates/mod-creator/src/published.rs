//! Makes a mod whose files are already in a release of GitHub. Only its `mod.yml` is missing.

use moogle_repository_import::{NewDownload, NewRecipe, is_for_game, write_recipe};
use moogle_source_download::{Releases, repository_name};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::Progress;
use crate::details::ModDetails;
use crate::error::{Error, Result};
use crate::game::{self, Game, Kind};
use crate::icon;
use crate::mod_folder::{about, free_folder, write_all, write_icon};

/// The files of the last release of a repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedFiles {
    /// Its owner and its name, with a slash.
    pub repository: String,
    pub version: String,
    pub files: Vec<PublishedFile>,
    /// The ones that have nothing for this game, such as an installer.
    pub left_out: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublishedFile {
    pub name: String,
    pub size: u64,
}

/// A file that the mod uses.
#[derive(Debug, Clone, Deserialize)]
pub struct ChosenFile {
    pub name: String,
    /// The part of the mod that it belongs to. Without one, it is always used.
    #[serde(default)]
    pub option: Option<String>,
}

/// Asks for the files of a repository, which is `owner/name`. They are not downloaded.
pub fn published_files(
    releases: &dyn Releases,
    repository: &str,
    game: &str,
    progress: Progress<'_>,
) -> Result<PublishedFiles> {
    let game = find(game)?;
    let repository = repository_name(&format!("https://github.com/{repository}"))
        .ok_or_else(|| Error::NeededMod(repository.to_owned()))?;
    let release = releases.last(&repository)?;
    let mut found = PublishedFiles {
        repository,
        version: release.version.clone(),
        files: Vec::new(),
        left_out: Vec::new(),
    };
    let published = release.all_files();
    for (number, file) in published.iter().enumerate() {
        if !progress("connecting", number as u64, published.len() as u64) {
            return Err(Error::Cancelled);
        }
        if is_for_game(releases, file, game.id)? {
            found.files.push(PublishedFile {
                name: file.name.clone(),
                size: file.size,
            });
        } else {
            found.left_out.push(file.name.clone());
        }
    }
    Ok(found)
}

/// Makes a new folder inside `destination` with the `mod.yml` and the icon, for the repository that
/// has the release.
pub fn create_for_release(
    game: &str,
    details: &ModDetails,
    files: &[ChosenFile],
    destination: &Path,
) -> Result<PathBuf> {
    let game = find(game)?;
    if files.is_empty() {
        return Err(Error::NoFiles);
    }
    let output = free_folder(destination, &details.name)?;
    let written = details.check(game.id)?;
    let picture = details.icon.as_deref().map(icon::read).transpose()?;
    let downloads = files.iter().map(|file| {
        let option = file.option.as_deref().map(str::trim);
        NewDownload {
            file: file.name.clone(),
            option,
            group: option.and_then(|option| written.groups.get(option).map(String::as_str)),
        }
    });
    let downloads = downloads.collect();
    write_all(&output, |folder| {
        let logo = write_icon(folder, picture.as_ref())?;
        let recipe = NewRecipe {
            downloads,
            ..about(&written, game.id, logo.as_deref())
        };
        Ok(write_recipe(folder, &recipe)?)
    })?;
    Ok(output)
}

/// In the HD collections, the `mod.yml` also has to say where each file goes.
fn find(game: &str) -> Result<Game> {
    let game = game::find(game)?;
    if game.kind == Kind::Collection {
        return Err(Error::UnknownGame);
    }
    Ok(game)
}
