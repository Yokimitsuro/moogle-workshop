//! Reads the `tool.yml` of a repository, and downloads its last version.

use moogle_modding_tools::{MAX_RECIPE_BYTES, Recipe, System, ToolFolder, unpack};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

use super::Result;
use crate::downloads::release_file::{download, last_release, mark_as_downloaded};
use crate::github::{body, file_url, get, picture};

/// A tool whose files are ready in a temporary folder.
#[derive(Serialize, Deserialize)]
pub(crate) struct PreparedTool {
    pub(super) version: String,
    pub(super) title: Option<String>,
    pub(super) description: Option<String>,
    pub(super) program: Option<String>,
    pub(super) files: BTreeMap<String, String>,
}

/// `None` when the repository has no `tool.yml`. The inner error is of its author.
pub(super) fn recipe(
    repository: &str,
) -> Result<Option<std::result::Result<Recipe, moogle_modding_tools::ToolError>>> {
    let answer = get(&file_url(repository, "tool.yml"))?;
    if answer.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    Ok(Some(Recipe::read(&body(answer, MAX_RECIPE_BYTES)?)))
}

/// It runs in the helper process: the download can come from anyone.
pub(crate) fn prepare(
    repository: &str,
    folder: &Path,
    progress: &dyn Fn(&str, u64, Option<u64>),
) -> Result<PreparedTool> {
    progress("connecting", 0, None);
    let recipe = recipe(repository)?.ok_or("This tool cannot be installed from here")?;
    last_version(repository, recipe.map_err(text)?, folder, progress)
}

fn text(error: moogle_modding_tools::ToolError) -> String {
    error.to_string()
}

fn last_version(
    repository: &str,
    recipe: Recipe,
    folder: &Path,
    progress: &dyn Fn(&str, u64, Option<u64>),
) -> Result<PreparedTool> {
    let system = System::current();
    let build = system.and_then(|system| Some((system, recipe.build(system)?)));
    let (system, build) = build.ok_or("This tool has no version for this system")?;
    let release = last_release(repository)?;
    let file = release
        .file(&build.download)
        .map_err(|error| error.to_string())?;

    let downloaded = folder.join("download");
    download(file, &downloaded, &|done, total| {
        progress("downloading", done, Some(total));
    })?;
    let files = ToolFolder::files_in(folder);
    let unpacked = unpack(
        &downloaded,
        &file.name,
        build.open.as_deref(),
        system,
        &files,
        &|done, total| progress("extracting", done, Some(total)),
    )
    .map_err(text)?;
    if downloaded.exists() {
        std::fs::remove_file(&downloaded).map_err(|error| error.to_string())?;
    }
    if let Some(program) = &unpacked.program {
        mark_as_downloaded(&files.join(program), &file.url);
    }
    if let Some(picture) = picture(repository) {
        std::fs::write(ToolFolder::picture_in(folder), picture)
            .map_err(|error| error.to_string())?;
    }
    Ok(PreparedTool {
        version: release.version,
        title: recipe.title,
        description: recipe.description,
        program: unpacked.program,
        files: unpacked.files,
    })
}
