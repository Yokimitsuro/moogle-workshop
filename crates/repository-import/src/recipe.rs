//! Writes the `mod.yml` of a new mod.

use serde::Serialize;
use std::fs;
use std::path::Path;

use crate::error::ImportError;
use crate::games::recipe_name;
use crate::manifest::parse;
use crate::review::check_assets;

/// The two values of an option. Some programs read `No` and `Yes` as something that is not text.
const OFF: &str = "Disabled";
const ON: &str = "Enabled";

/// A mod that puts its files in the game as they are.
pub struct NewRecipe<'a> {
    pub title: &'a str,
    pub author: &'a str,
    pub description: Option<&'a str>,
    pub game: &'a str,
    /// Path of the icon inside the folder.
    pub logo: Option<&'a str>,
    /// Their paths inside the folder are the same as in the game.
    pub files: Vec<&'a str>,
    pub options: Vec<NewOption<'a>>,
}

/// Files that are only used when the player turns them on.
pub struct NewOption<'a> {
    pub key: &'a str,
    pub title: &'a str,
    /// The folder that has the files, with the same paths as in the game.
    pub folder: String,
    pub files: Vec<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recipe<'a> {
    title: &'a str,
    original_author: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    game: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    logo: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    preferences: Vec<Preference<'a>>,
    assets: Vec<Asset<'a>>,
}

#[derive(Serialize)]
struct Preference<'a> {
    title: &'a str,
    key: &'a str,
    #[serde(rename = "type")]
    kind: &'static str,
    options: [&'static str; 2],
    value: &'static str,
}

#[derive(Serialize)]
struct Asset<'a> {
    name: &'a str,
    method: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    condition: Option<Condition<'a>>,
    source: [Source; 1],
}

#[derive(Serialize)]
struct Condition<'a> {
    key: &'a str,
    value: &'static str,
}

#[derive(Serialize)]
struct Source {
    name: String,
}

/// Writes it in `folder`, which already has the files. Fails when the mod could not be imported.
pub fn write_recipe(folder: &Path, recipe: &NewRecipe<'_>) -> Result<(), ImportError> {
    let game = recipe_name(recipe.game)
        .ok_or_else(|| ImportError::UnsupportedGame(recipe.game.to_owned()))?;
    let preferences = recipe.options.iter().map(|option| Preference {
        title: option.title,
        key: option.key,
        kind: "options",
        options: [OFF, ON],
        value: OFF,
    });
    let files = recipe.files.iter().map(|name| Asset {
        name,
        method: "copy",
        condition: None,
        source: [Source {
            name: (*name).to_owned(),
        }],
    });
    // The last change of a file is the one that is used, so the options go after.
    let optional = recipe.options.iter().flat_map(|option| {
        option.files.iter().map(|name| Asset {
            name,
            method: "copy",
            condition: Some(Condition {
                key: option.key,
                value: ON,
            }),
            source: [Source {
                name: format!("{}/{name}", option.folder),
            }],
        })
    });
    let text = serde_yaml_ng::to_string(&Recipe {
        title: recipe.title,
        original_author: recipe.author,
        description: recipe.description,
        game,
        logo: recipe.logo,
        preferences: preferences.collect(),
        assets: files.chain(optional).collect(),
    })
    .map_err(|error| ImportError::Manifest(error.to_string()))?;
    // Nobody should receive a mod that the application cannot read.
    let has_missing_files = check_assets(folder, &parse(text.as_bytes())?)?;
    if has_missing_files {
        return Err(ImportError::MissingFiles);
    }
    fs::write(folder.join("mod.yml"), text)?;
    Ok(())
}
