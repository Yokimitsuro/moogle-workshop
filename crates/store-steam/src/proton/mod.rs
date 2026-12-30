//! How Steam starts a Windows game on Linux: Proton inside a container of Steam.
//! Steam can only start the launcher of a collection, so the application uses the same
//! programs to start one game.

mod sandbox;
#[cfg(test)]
mod tests;

use moogle_domain::GameCommand;
use serde::Deserialize;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

use crate::DiscoveryLimits;
use crate::manifest::{install_folder, parse_library_folders, read_limited_utf8};
use crate::update_guard::installed_product;
use sandbox::Sandbox;

/// Proton writes here which version of it the game uses.
const PREFIX_INFO: &str = "config_info";
const TOOL_MANIFEST: &str = "toolmanifest.vdf";
const MAX_MANIFEST: u64 = 64 * 1024;
/// Proton needs one container; more levels are not expected.
const MAX_TOOLS: usize = 4;
/// Ends what is still open of the last game before it starts the next one.
const VERB: &str = "waitforexitandrun";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtonError {
    #[error("Only the games of Steam can be started on Linux")]
    NotFromSteam,
    #[error("Open this collection once from Steam, so that Steam prepares Proton")]
    NotPrepared,
    #[error("The Proton files of this collection cannot be read: {0}")]
    Unreadable(String),
}

/// Prepares the command that starts `game`, a program inside the collection of `root`.
/// `folders` are other folders that the game has to see.
pub fn proton_command(
    root: &Path,
    game: &Path,
    folders: &[&Path],
) -> Result<GameCommand, ProtonError> {
    command_in(dirs::home_dir().as_deref(), root, game, folders)
}

fn command_in(
    home: Option<&Path>,
    root: &Path,
    game: &Path,
    folders: &[&Path],
) -> Result<GameCommand, ProtonError> {
    let collection = installed_product(root)
        .map_err(ProtonError::Unreadable)?
        .ok_or(ProtonError::NotFromSteam)?;
    let data = collection
        .steamapps
        .join("compatdata")
        .join(collection.app_id);
    let prefix = Prefix::find(&data, home, &collection.steamapps)?;
    let tools = tools(prefix.proton, &prefix.libraries)?;

    // The container comes first, then Proton and then the game.
    let mut command = Vec::<OsString>::new();
    for tool in tools.iter().rev() {
        command.extend(tool.command()?);
    }
    command.push(game.into());
    let mut command = command.into_iter();
    let program = command.next().ok_or(ProtonError::NotPrepared)?;

    let app_id = || OsString::from(collection.app_id);
    let flatpak = prefix.sandbox.map(|_| Sandbox::with_folders(folders));
    let folders = folders.iter().map(|folder| folder.to_path_buf());
    Ok(GameCommand {
        program: program.into(),
        arguments: command.collect(),
        variables: vec![
            ("SteamAppId", app_id()),
            ("SteamGameId", app_id()),
            ("STEAM_COMPAT_APP_ID", app_id()),
            ("STEAM_COMPAT_DATA_PATH", data.into()),
            ("STEAM_COMPAT_CLIENT_INSTALL_PATH", prefix.steam.into()),
            ("STEAM_COMPAT_INSTALL_PATH", root.into()),
            ("STEAM_COMPAT_LIBRARY_PATHS", list(prefix.libraries)?),
            (
                "STEAM_COMPAT_TOOL_PATHS",
                list(tools.into_iter().map(|tool| tool.folder))?,
            ),
            ("STEAM_COMPAT_MOUNTS", list(folders)?),
        ],
        flatpak,
    })
}

fn list(paths: impl IntoIterator<Item = PathBuf>) -> Result<OsString, ProtonError> {
    std::env::join_paths(paths).map_err(|error| ProtonError::Unreadable(error.to_string()))
}

/// The folders that the last start of the collection used.
struct Prefix {
    proton: PathBuf,
    steam: PathBuf,
    /// The `steamapps` folders of this Steam, starting with the one of the collection.
    libraries: Vec<PathBuf>,
    sandbox: Option<Sandbox>,
}

impl Prefix {
    /// The same path means one folder for Steam and another for Steam from Flatpak, so the
    /// right one is the Steam that has the collection in its list.
    fn find(data: &Path, home: Option<&Path>, collection: &Path) -> Result<Self, ProtonError> {
        let info = read_limited_utf8(&data.join(PREFIX_INFO), MAX_MANIFEST)
            .map_err(|_| ProtonError::NotPrepared)?;
        let sandbox = home.and_then(Sandbox::of);
        let is_inside = |steam: &Path| sandbox.as_ref().is_some_and(|one| one.contains(steam));
        Self::read(&info, None, collection)
            .filter(|found| !is_inside(&found.steam))
            .or_else(|| Self::read(&info, Some(sandbox?), collection))
            .ok_or(ProtonError::NotPrepared)
    }

    fn read(info: &str, sandbox: Option<Sandbox>, collection: &Path) -> Option<Self> {
        let real = |path: &Path| match &sandbox {
            Some(sandbox) => sandbox.real(path),
            None => path.to_owned(),
        };
        // Its lines change between versions: some are folders of Proton, and one is Steam.
        let folders = info.lines().map(Path::new);
        let folders = folders.filter(|path| path.is_absolute()).map(real);
        let folders = folders.collect::<Vec<_>>();
        let proton = folders
            .iter()
            .flat_map(|folder| folder.ancestors())
            .find(|folder| folder.join("proton").is_file() && folder.join(TOOL_MANIFEST).is_file())?
            .to_owned();
        let steam = folders
            .iter()
            .find(|folder| folder.join("steamapps").is_dir())?
            .to_owned();
        let libraries = libraries(&steam, collection, &real)?;
        Some(Self {
            proton,
            steam,
            libraries,
            sandbox,
        })
    }
}

/// `None` when the collection is not in the list of this Steam.
fn libraries(
    steam: &Path,
    collection: &Path,
    real: &impl Fn(&Path) -> PathBuf,
) -> Option<Vec<PathBuf>> {
    let main = steam.join("steamapps");
    let limits = DiscoveryLimits::default();
    let listed = parse_library_folders(
        &main.join("libraryfolders.vdf"),
        limits.max_library_manifest_bytes,
    )
    .unwrap_or_default();
    let others = listed
        .into_values()
        .take(limits.max_libraries)
        .map(|folder| real(Path::new(&folder.path)).join("steamapps"));
    let same = collection.canonicalize().ok();
    let mut is_listed = false;
    let mut libraries = vec![collection.to_owned()];
    for library in std::iter::once(main).chain(others) {
        if !library.is_absolute() || !library.is_dir() {
            continue;
        }
        if library.canonicalize().ok() == same {
            is_listed = true;
        } else if !libraries.contains(&library) {
            libraries.push(library);
        }
    }
    is_listed.then_some(libraries)
}

#[derive(Deserialize)]
struct ToolManifest {
    commandline: String,
    /// The tool that has to start this one.
    #[serde(default)]
    require_tool_appid: Option<String>,
}

struct Tool {
    folder: PathBuf,
    manifest: ToolManifest,
}

impl Tool {
    fn read(folder: PathBuf) -> Result<Self, ProtonError> {
        let text = read_limited_utf8(&folder.join(TOOL_MANIFEST), MAX_MANIFEST)
            .map_err(|error| ProtonError::Unreadable(error.to_string()))?;
        let (manifest, _) = keyvalues_serde::from_str_with_key::<ToolManifest>(&text)
            .map_err(|error| ProtonError::Unreadable(error.to_string()))?;
        Ok(Self { folder, manifest })
    }

    /// The program is written from the folder of the tool, for example `/proton %verb%`.
    fn command(&self) -> Result<Vec<OsString>, ProtonError> {
        let mut parts = self.manifest.commandline.split_whitespace();
        let program = Path::new(parts.next().unwrap_or_default().trim_start_matches('/'));
        let is_inside = program
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        let path = self.folder.join(program);
        if !is_inside || !path.is_file() {
            return Err(ProtonError::NotPrepared);
        }
        let arguments = parts.map(|part| part.replace("%verb%", VERB).into());
        Ok(std::iter::once(path.into()).chain(arguments).collect())
    }
}

/// Proton and the tools that it needs around it.
fn tools(proton: PathBuf, libraries: &[PathBuf]) -> Result<Vec<Tool>, ProtonError> {
    let mut tools = vec![Tool::read(proton)?];
    while let Some(next) = tools
        .last()
        .and_then(|tool| tool.manifest.require_tool_appid.clone())
    {
        if tools.len() == MAX_TOOLS || next.is_empty() || !next.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(ProtonError::Unreadable(TOOL_MANIFEST.into()));
        }
        let folder = libraries
            .iter()
            .find_map(|library| install_folder(library, &next))
            .ok_or(ProtonError::NotPrepared)?;
        tools.push(Tool::read(folder)?);
    }
    Ok(tools)
}
