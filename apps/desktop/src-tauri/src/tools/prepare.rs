//! Reads the `tool.yml` of a repository, and downloads its last version.

use moogle_modding_tools::{MAX_RECIPE_BYTES, Recipe, Release, System, ToolFolder, unpack};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

use super::Result;
use crate::downloads::release_file::download;
use crate::github::{body, file_url, get, picture};

const MAX_RELEASE_BYTES: u64 = 4 * 1024 * 1024;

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

fn last_release(repository: &str) -> Result<Release> {
    let url = format!("https://api.github.com/repos/{repository}/releases/latest");
    let answer = get(&url)?;
    match answer.status() {
        StatusCode::NOT_FOUND => Err("This tool has no published version yet".into()),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            Err("GitHub download limit reached".into())
        }
        _ => Release::read(&body(answer, MAX_RELEASE_BYTES)?).map_err(text),
    }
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
    let file = release.file(&build.download).map_err(text)?;

    let downloaded = folder.join("download");
    download(repository, file, &downloaded, &|done, total| {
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

/// The browsers do the same, so Windows checks the program the first time that it opens. Some
/// disks cannot save the mark.
fn mark_as_downloaded(program: &Path, url: &str) {
    #[cfg(windows)]
    {
        let mut mark = program.as_os_str().to_owned();
        mark.push(":Zone.Identifier");
        let text = format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={url}\r\n");
        let _ = std::fs::write(mark, text);
    }
    #[cfg(not(windows))]
    let _ = (program, url);
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn windows_sees_that_a_program_was_downloaded() {
        let temp = tempfile::tempdir().unwrap();
        let program = temp.path().join("Tool.exe");
        std::fs::write(&program, "program").unwrap();
        super::mark_as_downloaded(&program, "https://github.com/a/b");
        let mark = temp.path().join("Tool.exe:Zone.Identifier");
        let mark = std::fs::read_to_string(mark).unwrap();
        assert!(mark.contains("ZoneId=3\r\n"));
        assert_eq!(std::fs::read(&program).unwrap(), b"program");
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
    }
}
