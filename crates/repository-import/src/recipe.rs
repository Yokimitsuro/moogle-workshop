//! Writes the `mod.yml` of a new mod.

use serde::Serialize;
use std::fs;
use std::path::Path;

use crate::error::ImportError;
use crate::games::recipe_name;
use crate::manifest::parse;
use crate::review::check_assets;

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
    assets: Vec<Asset<'a>>,
}

#[derive(Serialize)]
struct Asset<'a> {
    name: &'a str,
    method: &'static str,
    source: [Source<'a>; 1],
}

#[derive(Serialize)]
struct Source<'a> {
    name: &'a str,
}

/// Writes it in `folder`, which already has the files. Fails when the mod could not be imported.
pub fn write_recipe(folder: &Path, recipe: &NewRecipe<'_>) -> Result<(), ImportError> {
    let game = recipe_name(recipe.game)
        .ok_or_else(|| ImportError::UnsupportedGame(recipe.game.to_owned()))?;
    let assets = recipe.files.iter().map(|name| Asset {
        name,
        method: "copy",
        source: [Source { name }],
    });
    let text = serde_yaml_ng::to_string(&Recipe {
        title: recipe.title,
        original_author: recipe.author,
        description: recipe.description,
        game,
        logo: recipe.logo,
        assets: assets.collect(),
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
