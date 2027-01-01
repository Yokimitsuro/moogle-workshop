//! Writes the `mod.yml` of a new mod, and reads the one of its last version.

use moogle_adapter_pc::has_videos;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::error::ImportError;
use crate::games::recipe_name;
use crate::limits::MAX_MANIFEST_BYTES;
use crate::manifest::parse;
use crate::review::check_assets;

const RECIPE: &str = "mod.yml";
/// The two values of an option. Some programs read `No` and `Yes` as something that is not text.
const OFF: &str = "Disabled";
const ON: &str = "Enabled";
/// The value of a group when none of its options is on.
const NONE: &str = "Original";

/// A mod that puts its files in the game as they are.
pub struct NewRecipe<'a> {
    pub title: &'a str,
    pub author: &'a str,
    pub description: Option<&'a str>,
    pub game: &'a str,
    /// Path of the icon inside the folder.
    pub logo: Option<&'a str>,
    /// The other mods that it needs, as `owner/repository`.
    pub dependencies: Vec<&'a str>,
    /// The files of the release. The ones of the mod are inside.
    pub downloads: Vec<NewDownload<'a>>,
    /// Their paths inside the folder are the same as in the game.
    pub files: Vec<&'a str>,
    pub options: Vec<NewOption<'a>>,
}

/// Files that are only used when the player turns them on.
pub struct NewOption<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub group: Option<NewGroup<'a>>,
    /// The folder that has the files, with the same paths as in the game.
    pub folder: String,
    pub files: Vec<&'a str>,
}

/// Of the options with the same group, the player turns on only one, or none.
#[derive(Clone, Copy)]
pub struct NewGroup<'a> {
    pub key: &'a str,
    pub title: &'a str,
}

/// A file of the release. With an option, the player can leave it out.
#[derive(Serialize)]
pub struct NewDownload<'a> {
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recipe<'a> {
    title: &'a str,
    original_author: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    #[serde(flatten)]
    game: Scope,
    #[serde(skip_serializing_if = "Option::is_none")]
    logo: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dependencies: Vec<Dependency<'a>>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    download: &'a [NewDownload<'a>],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    preferences: Vec<Preference<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    assets: Vec<Asset<'a>>,
}

/// The game of the mod. The programs that do not know the preferences would use every option at
/// once. They only leave them off in a collection of mods, and it can have only one game.
#[derive(Clone, Copy, Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
enum Scope {
    Game {
        game: &'static str,
    },
    Collection {
        is_collection: bool,
        collection_games: [&'static str; 1],
    },
}

#[derive(Serialize)]
struct Dependency<'a> {
    name: &'a str,
}

#[derive(Serialize)]
struct Preference<'a> {
    title: &'a str,
    key: &'a str,
    #[serde(rename = "type")]
    kind: &'static str,
    options: Vec<String>,
    value: String,
}

#[derive(Serialize)]
struct Asset<'a> {
    name: &'a str,
    method: &'static str,
    #[serde(flatten)]
    collection: Option<InCollection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    condition: Option<Condition<'a>>,
    source: [Source; 1],
}

/// What a change says inside a [`Scope::Collection`].
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct InCollection {
    game: &'static str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    collection_optional: bool,
}

#[derive(Clone, Copy, Serialize)]
struct Condition<'a> {
    key: &'a str,
    value: &'a str,
}

#[derive(Serialize)]
struct Source {
    name: String,
}

/// Writes it in `folder`, which already has the files, except the ones of the release. Fails when
/// the mod could not be imported.
pub fn write_recipe(folder: &Path, recipe: &NewRecipe<'_>) -> Result<(), ImportError> {
    let game = recipe_name(recipe.game)
        .ok_or_else(|| ImportError::UnsupportedGame(recipe.game.to_owned()))?;
    // The parts of a release are options without saying it here.
    let has_release = !recipe.downloads.is_empty();
    let is_collection = !has_release && !recipe.options.is_empty() && has_videos(recipe.game);
    let in_collection = |collection_optional| {
        is_collection.then_some(InCollection {
            game,
            collection_optional,
        })
    };
    let files = recipe.files.iter().map(|name| Asset {
        name,
        method: "copy",
        collection: in_collection(false),
        condition: None,
        source: [Source {
            name: (*name).to_owned(),
        }],
    });
    // The last change of a file is the one that is used, so the options go after.
    let optional = recipe.options.iter().flat_map(|option| {
        let condition = (!has_release).then(|| option.condition());
        option.files.iter().map(move |name| Asset {
            name,
            method: "copy",
            collection: in_collection(true),
            condition,
            source: [Source {
                name: format!("{}/{name}", option.folder),
            }],
        })
    });
    let text = serde_yaml_ng::to_string(&Recipe {
        title: recipe.title,
        original_author: recipe.author,
        description: recipe.description,
        game: if is_collection {
            Scope::Collection {
                is_collection,
                collection_games: [game],
            }
        } else {
            Scope::Game { game }
        },
        logo: recipe.logo,
        dependencies: recipe
            .dependencies
            .iter()
            .map(|name| Dependency { name })
            .collect(),
        download: &recipe.downloads,
        preferences: if has_release {
            Vec::new()
        } else {
            preferences(&recipe.options)
        },
        assets: files.chain(optional).collect(),
    })
    .map_err(|error| ImportError::Manifest(error.to_string()))?;
    // Nobody should receive a mod that the application cannot read.
    let manifest = parse(text.as_bytes())?;
    if !has_release && check_assets(folder, &manifest)? {
        return Err(ImportError::MissingFiles);
    }
    fs::write(folder.join(RECIPE), text)?;
    Ok(())
}

impl<'a> NewOption<'a> {
    fn condition(&self) -> Condition<'a> {
        match self.group {
            Some(group) => Condition {
                key: group.key,
                value: self.title,
            },
            None => Condition {
                key: self.key,
                value: ON,
            },
        }
    }
}

/// One for each option that is alone, and one for each group.
fn preferences<'a>(options: &[NewOption<'a>]) -> Vec<Preference<'a>> {
    let mut preferences = Vec::<Preference<'a>>::new();
    for option in options {
        let Some(group) = option.group else {
            preferences.push(Preference {
                title: option.title,
                key: option.key,
                kind: "options",
                options: vec![OFF.to_owned(), ON.to_owned()],
                value: OFF.to_owned(),
            });
            continue;
        };
        if preferences.iter().any(|other| other.key == group.key) {
            continue;
        }
        let in_group = options.iter().filter(|other| {
            let other = other.group.as_ref();
            other.is_some_and(|other| other.key == group.key)
        });
        let titles: Vec<_> = in_group.map(|option| option.title.to_owned()).collect();
        let none = none_of(&titles);
        preferences.push(Preference {
            title: group.title,
            key: group.key,
            kind: "options",
            options: std::iter::once(none.clone()).chain(titles).collect(),
            value: none,
        });
    }
    preferences
}

/// The author can also have an option with that name.
fn none_of(titles: &[String]) -> String {
    let mut none = NONE.to_owned();
    while titles.iter().any(|title| title.eq_ignore_ascii_case(&none)) {
        none.push('.');
    }
    none
}

/// What a `mod.yml` says about its mod, to go on from it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownRecipe {
    pub title: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
    /// The other mods that it needs, as `owner/repository`.
    pub dependencies: Vec<String>,
    /// The name of each option that is in a group, and its group.
    pub groups: BTreeMap<String, String>,
}

/// It is empty when the folder does not have one, or when it cannot be read.
#[must_use]
pub fn read_recipe(folder: &Path) -> KnownRecipe {
    let path = folder.join(RECIPE);
    let is_small = fs::metadata(&path).is_ok_and(|found| found.len() <= MAX_MANIFEST_BYTES);
    let text = is_small.then(|| fs::read(path).ok()).flatten();
    let Some(manifest) = text.and_then(|text| parse(&text).ok()) else {
        return KnownRecipe::default();
    };
    let groups = manifest.preference_options().into_iter();
    KnownRecipe {
        groups: groups
            .filter_map(|option| Some((option.name, option.group?)))
            .collect(),
        title: (!manifest.title.is_empty()).then_some(manifest.title),
        author: manifest.original_author,
        description: manifest.description,
        dependencies: manifest
            .dependencies
            .unwrap_or_default()
            .into_iter()
            .map(|dependency| dependency.name)
            .collect(),
    }
}
