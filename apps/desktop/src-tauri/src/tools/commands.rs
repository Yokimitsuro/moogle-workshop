//! What the interface can ask for.

use moogle_modding_tools::{InstalledTool, System, ToolFolder};
use serde::Serialize;
use tauri::{AppHandle, Manager as _};
use tauri_plugin_opener::OpenerExt;

use super::storage::Storage;
use super::versions::outdated;
use super::{Listing, Result, open::open, prepare::recipe};
use crate::github::search::{Listed, find, search};
use crate::github::{checked_repository, picture, picture_text};
use crate::imports::jobs::Job;
use crate::imports::{Output, Request, worker};

const TOOL_TOPIC: &str = "moogle-workshop-tool";

#[derive(Debug, Clone, Serialize)]
pub struct ToolCatalog {
    tools: Vec<Listed>,
    complete: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
enum Availability {
    Installable,
    /// Without a `tool.yml`, only its page can be opened.
    Page,
    OtherSystem,
    /// Its author has to correct the `tool.yml`.
    Damaged,
}

#[derive(Debug, Serialize)]
pub struct ToolDetails {
    icon: Option<String>,
    title: Option<String>,
    description: Option<String>,
    availability: Availability,
    /// What is wrong in the `tool.yml`.
    problem: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ToolSummary {
    repository: String,
    version: String,
    title: String,
    description: Option<String>,
    games: Vec<String>,
    icon: Option<String>,
    /// Without a known program, only its folder can be opened.
    opens: bool,
}

pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

fn tool_folder(app: &AppHandle) -> Result<ToolFolder> {
    Storage::read(app)?.tools()
}

pub(super) fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[tauri::command]
pub async fn tool_catalog(app: AppHandle, refresh: bool) -> Result<ToolCatalog> {
    blocking(move || {
        app.state::<Listing>().load(refresh, || {
            let found = find(&[(TOOL_TOPIC, 1)], &search)?;
            Ok(ToolCatalog {
                tools: found.repositories,
                complete: found.complete,
            })
        })
    })
    .await
}

/// Read when the card of a tool comes into view.
#[tauri::command]
pub async fn tool_details(repository: String) -> Result<ToolDetails> {
    blocking(move || {
        let repository = checked_repository(&repository)?;
        std::thread::scope(|scope| {
            let icon = scope.spawn(|| picture(repository));
            let recipe = recipe(repository)?;
            let icon = icon.join().ok().flatten();
            let icon = icon.as_deref().and_then(picture_text);
            let empty = |availability, problem| ToolDetails {
                icon: icon.clone(),
                title: None,
                description: None,
                availability,
                problem,
            };
            Ok(match recipe {
                None => empty(Availability::Page, None),
                Some(Err(error)) => empty(Availability::Damaged, Some(error.to_string())),
                Some(Ok(recipe)) => {
                    let build = System::current().and_then(|system| recipe.build(system));
                    let availability = match build {
                        Some(_) => Availability::Installable,
                        None => Availability::OtherSystem,
                    };
                    ToolDetails {
                        title: recipe.title,
                        description: recipe.description,
                        ..empty(availability, None)
                    }
                }
            })
        })
    })
    .await
}

fn summaries(folder: &ToolFolder) -> Result<Vec<ToolSummary>> {
    let tools = folder.installed().map_err(text)?;
    let summary = |tool: InstalledTool| ToolSummary {
        icon: folder
            .picture(&tool.repository)
            .as_deref()
            .and_then(picture_text),
        opens: tool.program.is_some(),
        repository: tool.repository,
        version: tool.version,
        title: tool.title,
        description: tool.description,
        games: tool.games,
    };
    Ok(tools.into_iter().map(summary).collect())
}

#[tauri::command]
pub async fn installed_tools(app: AppHandle) -> Result<Vec<ToolSummary>> {
    blocking(move || {
        let folder = tool_folder(&app)?;
        // A change can have been interrupted the last time.
        let _ = folder.recover();
        summaries(&folder)
    })
    .await
}

/// Installs the last version of a tool of the list, or updates one that is installed.
#[tauri::command]
pub async fn install_tool(
    app: AppHandle,
    repository: String,
    operation_id: String,
) -> Result<Vec<ToolSummary>> {
    blocking(move || {
        let repository = checked_repository(&repository)?;
        let job = Job::start(&app, operation_id)?;
        let folder = tool_folder(&app)?;
        folder.recover().map_err(text)?;
        let (repository, games) = known_tool(&app, &folder, repository)?;
        let prepared = folder.prepare().map_err(text)?;
        let request = Request::Tool {
            repository: repository.clone(),
            directory: prepared.path().to_owned(),
        };
        let Output::Tool(found) = worker(&job, request)? else {
            return Err("Unexpected worker result".into());
        };
        let name = repository.split_once('/').map(|(_, name)| name.to_owned());
        let tool = InstalledTool {
            title: found.title.or(name).unwrap_or_default(),
            repository,
            version: found.version,
            description: found.description,
            games,
            program: found.program,
            files: found.files,
        };
        job.commit()?;
        folder.install(prepared, &tool).map_err(text)?;
        summaries(&folder)
    })
    .await
}

/// The name of a tool as GitHub writes it, and its games. Only the ones of the list and the
/// installed ones are known.
fn known_tool(
    app: &AppHandle,
    folder: &ToolFolder,
    repository: &str,
) -> Result<(String, Vec<String>)> {
    let listed = app.state::<Listing>().last()?.and_then(|catalog| {
        let mut tools = catalog.tools.into_iter();
        tools.find(|tool| tool.repository.eq_ignore_ascii_case(repository))
    });
    if let Some(tool) = listed {
        let games = tool.games.into_iter().map(str::to_owned).collect();
        return Ok((tool.repository, games));
    }
    let installed = folder.find(repository).map_err(text)?;
    Ok((installed.repository, installed.games))
}

#[tauri::command]
pub async fn remove_tool(app: AppHandle, repository: String) -> Result<Vec<ToolSummary>> {
    blocking(move || {
        let folder = tool_folder(&app)?;
        folder.remove(&repository).map_err(text)?;
        summaries(&folder)
    })
    .await
}

#[tauri::command]
pub async fn open_tool(app: AppHandle, repository: String) -> Result<()> {
    blocking(move || {
        let folder = tool_folder(&app)?;
        let tool = folder.find(&repository).map_err(text)?;
        let files = folder.files(&repository).map_err(text)?;
        let program = tool.program.ok_or("This tool has no known program")?;
        let program = files.join(program);
        if !program.is_file() {
            return Err("The program of this tool is missing".into());
        }
        let own_folder = program.parent().unwrap_or(&files);
        open(&program, own_folder)
    })
    .await
}

#[tauri::command]
pub async fn open_tool_folder(app: AppHandle, repository: String) -> Result<()> {
    let files = tool_folder(&app)?.files(&repository).map_err(text)?;
    app.opener()
        .open_path(files.to_string_lossy(), None::<&str>)
        .map_err(text)
}

/// The repositories of the installed tools that have a newer version.
#[tauri::command]
pub async fn outdated_tools(app: AppHandle) -> Result<Vec<String>> {
    blocking(move || {
        let tools = tool_folder(&app)?.installed().map_err(text)?;
        Ok(outdated(&tools))
    })
    .await
}
