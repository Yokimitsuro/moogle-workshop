//! What a folder has, before the mod is made.

use moogle_product_catalog::{MAX_MOD_INI_BYTES, MOD_INI, ModIni};
use moogle_repository_import::read_recipe;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::Progress;
use crate::error::{Error, Result};
use crate::folder::{self, FolderFile};
use crate::game::{self, Game, GameFiles, Kind};
use crate::icon::{ModIcon, read_icon};
use crate::options::{OPTIONS, take_options};
use crate::place::{ModFile, Placed, place};

/// A mod can have 50 000 files, with its icon and its list.
const MAX_FILES: usize = 49_900;

/// The files of the mod, or the ones of one of its options.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartReview {
    /// The files of the mod, as the game knows them.
    pub files: Vec<String>,
    pub size: u64,
    /// How many files are the same as in the game, so they are not part of the mod.
    pub unchanged: usize,
    /// Files that the game does not use, so they are not part of the mod.
    pub left_out: Vec<String>,
    /// Files for the same place as another one. Only the first is used.
    pub repeated: Vec<String>,
    /// Files that the installed game does not have. They can be new, or have a wrong name.
    pub unknown: Vec<String>,
}

/// A part of the mod that the player can turn on. Without files, it is not part of the mod yet.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionReview {
    pub name: String,
    pub folder: PathBuf,
    #[serde(flatten)]
    pub part: PartReview,
}

impl OptionReview {
    pub(crate) fn new(name: String, folder: PathBuf) -> Self {
        Self {
            name,
            folder,
            part: PartReview::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderReview {
    /// The name of the folder, or the one that the author wrote in its `mod.ini` or its `mod.yml`.
    /// It is empty when the folder only has the name of the game.
    pub name: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub icon: Option<ModIcon>,
    #[serde(flatten)]
    pub part: PartReview,
    pub options: Vec<OptionReview>,
    /// The group of each option, by its name, and the mods that this one needs. They come from the
    /// `mod.yml` of the folder.
    pub groups: BTreeMap<String, String>,
    pub needs: Vec<String>,
    /// The mod has scripts or libraries, and the player will have to accept them.
    pub runs_code: bool,
}

/// Looks at the files of a folder. Without `installed`, nobody knows whether the game has them.
pub fn review(
    root: &Path,
    game: &str,
    installed: Option<&dyn GameFiles>,
    progress: Progress<'_>,
) -> Result<FolderReview> {
    let game = game::find(game)?;
    let found = read(root, &game, installed, progress)?;
    Ok(describe(root, &game, &found))
}

/// The files of the folder, and where they go.
pub(crate) struct Found {
    pub(crate) always: Placed,
    pub(crate) options: Vec<PlacedOption>,
}

pub(crate) struct PlacedOption {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Path inside the folder of the person.
    path: String,
    pub(crate) placed: Placed,
}

impl Found {
    pub(crate) fn files(&self) -> impl Iterator<Item = &ModFile> {
        let options = self.options.iter().flat_map(|option| &option.placed.files);
        self.always.files.iter().chain(options)
    }

    /// The options that have something.
    pub(crate) fn used_options(&self) -> impl Iterator<Item = &PlacedOption> {
        let options = self.options.iter();
        options.filter(|option| !option.placed.files.is_empty())
    }
}

pub(crate) fn read(
    root: &Path,
    game: &Game,
    installed: Option<&dyn GameFiles>,
    progress: Progress<'_>,
) -> Result<Found> {
    let mut files = folder::list(root, progress)?;
    let options = take_options(root, &mut files)?;
    // They would be new files of the game, with a wrong place.
    let loose = files.extract_if(.., |file| is_in_options(&file.path));
    let loose: Vec<_> = loose.map(|file| file.path).collect();
    let mut found = Found {
        always: read_part(root, game, &files, installed, progress)?,
        options: Vec::with_capacity(options.len()),
    };
    found.always.left_out.extend(loose);
    for option in options {
        let folder = root.join(&option.path);
        let mut placed = read_part(&folder, game, &option.files, installed, progress)?;
        placed.move_to(&option.path);
        found.options.push(PlacedOption {
            id: option.id,
            name: option.name,
            path: option.path,
            placed,
        });
    }
    use_same_capitals(&mut found);
    if found.files().count() > MAX_FILES {
        return Err(Error::TooManyFiles);
    }
    Ok(found)
}

fn is_in_options(path: &str) -> bool {
    let folder = path.split_once('/').map(|(folder, _)| folder);
    folder.is_some_and(|folder| folder.eq_ignore_ascii_case(OPTIONS))
}

fn read_part(
    root: &Path,
    game: &Game,
    files: &[FolderFile],
    installed: Option<&dyn GameFiles>,
    progress: Progress<'_>,
) -> Result<Placed> {
    let mut placed = place(game, files, installed)?;
    if !progress("reviewing", 0, 0) {
        return Err(Error::Cancelled);
    }
    if let Some(installed) = installed {
        leave_out_unchanged(root, &mut placed, installed, progress)?;
    }
    Ok(placed)
}

/// An option replaces a file of the mod only if both names are the same, letter by letter.
fn use_same_capitals(found: &mut Found) {
    let mut names = BTreeMap::new();
    let options = found.options.iter_mut().map(|option| &mut option.placed);
    for placed in std::iter::once(&mut found.always).chain(options) {
        for file in &mut placed.files {
            let name = names
                .entry(file.target.to_lowercase())
                .or_insert_with(|| file.target.clone());
            file.target.clone_from(name);
        }
    }
}

fn leave_out_unchanged(
    root: &Path,
    placed: &mut Placed,
    installed: &dyn GameFiles,
    progress: Progress<'_>,
) -> Result<()> {
    let files = placed.files.iter();
    let sources: Vec<PathBuf> = files.map(|file| root.join(&file.source)).collect();
    let files = placed.files.iter().zip(&sources);
    let pairs: Vec<_> = files
        .map(|(file, source)| (file.target.as_str(), source.as_path()))
        .collect();
    let same = installed
        .compare(&pairs, progress)
        .ok_or(Error::Cancelled)?;
    let mut same = same.into_iter();
    let before = placed.files.len();
    placed.files.retain(|_| !same.next().unwrap_or(false));
    placed.unchanged += before - placed.files.len();
    Ok(())
}

pub(crate) fn describe(root: &Path, game: &Game, found: &Found) -> FolderReview {
    let placed = &found.always;
    let folder_name = root
        .file_name()
        .filter(|name| *name != game.folder.as_str())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let about = if game.is_days() {
        read_mod_ini(root, placed)
    } else {
        ModIni::default()
    };
    let recipe = read_recipe(root);
    let runs_code = |target: &str| match game.kind {
        Kind::Collection => {
            let target = target.to_ascii_lowercase();
            ["scripts/", "dll/", "dlls/"]
                .iter()
                .any(|folder| target.starts_with(folder))
        }
        Kind::Port => target.to_ascii_lowercase().ends_with(".dll"),
        Kind::Unreal => false,
    };
    let (icon_file, icon) = find_icon(root, placed).unzip();
    let mut part = describe_part(placed);
    part.left_out
        .retain(|file| Some(file) != icon_file.as_ref());
    let options = found.options.iter().map(|option| OptionReview {
        part: describe_part(&option.placed),
        ..OptionReview::new(
            option.name.clone(),
            root.join(&option.path).components().collect(),
        )
    });
    FolderReview {
        name: about.name.or(recipe.title).unwrap_or(folder_name),
        author: about.author.or(recipe.author),
        description: about.description.or(recipe.description),
        icon,
        part,
        options: options.collect(),
        groups: recipe.groups,
        needs: recipe.dependencies,
        runs_code: found.files().any(|file| runs_code(&file.target)),
    }
}

fn describe_part(placed: &Placed) -> PartReview {
    let files = placed.files.iter();
    PartReview {
        size: files.clone().map(|file| file.size).sum(),
        files: files.map(|file| file.target.clone()).collect(),
        unchanged: placed.unchanged,
        left_out: placed.left_out.clone(),
        repeated: placed.repeated.clone(),
        unknown: placed.unknown.clone(),
    }
}

/// 358/2 Days has a file with the name and the author of each mod.
fn read_mod_ini(root: &Path, placed: &Placed) -> ModIni {
    let mut files = placed.files.iter();
    files
        .find(|file| file.target.eq_ignore_ascii_case(MOD_INI) && file.size <= MAX_MOD_INI_BYTES)
        .and_then(|file| fs::read(root.join(&file.source)).ok())
        .map(|bytes| ModIni::read(&bytes))
        .unwrap_or_default()
}

/// The picture next to the files, and its name in the folder.
fn find_icon(root: &Path, placed: &Placed) -> Option<(String, ModIcon)> {
    ["icon.png", "icon.jpg", "icon.jpeg", "icon.webp"]
        .iter()
        .find_map(|name| {
            let used = placed.files.iter().map(|file| &file.source);
            let mut files = placed.left_out.iter().chain(used);
            let file = files.find(|file| file.eq_ignore_ascii_case(name))?;
            Some((file.clone(), read_icon(&root.join(file)).ok()?))
        })
}
