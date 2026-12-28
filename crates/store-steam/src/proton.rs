//! How Steam starts a Windows game on Linux: Proton inside a container of Steam.
//! Steam can only start the launcher of a collection, so the application uses the same
//! programs to start one game.

use serde::Deserialize;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

use crate::DiscoveryLimits;
use crate::manifest::{install_folder, parse_library_folders, read_limited_utf8};
use crate::update_guard::installed_product;

/// Proton writes here which version of it the game uses.
const PREFIX_INFO: &str = "config_info";
const TOOL_MANIFEST: &str = "toolmanifest.vdf";
const MAX_MANIFEST: u64 = 64 * 1024;
/// Proton needs one container; more levels are not expected.
const MAX_TOOLS: usize = 4;
/// Ends what is still open of the last game before it starts the next one.
const VERB: &str = "waitforexitandrun";

/// A program with everything that it needs to start a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameCommand {
    pub program: PathBuf,
    pub arguments: Vec<OsString>,
    pub variables: Vec<(&'static str, OsString)>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtonError {
    #[error("Only the games of Steam can be started on Linux")]
    NotFromSteam,
    #[error("Steam from Flatpak is not supported yet")]
    Flatpak,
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
    if is_flatpak(root) {
        return Err(ProtonError::Flatpak);
    }
    let collection = installed_product(root)
        .map_err(ProtonError::Unreadable)?
        .ok_or(ProtonError::NotFromSteam)?;
    let data = collection
        .steamapps
        .join("compatdata")
        .join(collection.app_id);
    let prefix = Prefix::read(&data)?;
    if is_flatpak(&prefix.steam) {
        return Err(ProtonError::Flatpak);
    }
    let libraries = libraries(&prefix.steam, &collection.steamapps);
    let tools = tools(prefix.proton, &libraries)?;

    // The container comes first, then Proton and then the game.
    let mut command = Vec::<OsString>::new();
    for tool in tools.iter().rev() {
        command.extend(tool.command()?);
    }
    command.push(game.into());
    let mut command = command.into_iter();
    let program = command.next().ok_or(ProtonError::NotPrepared)?;

    let app_id = || OsString::from(collection.app_id);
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
            ("STEAM_COMPAT_LIBRARY_PATHS", list(libraries)?),
            (
                "STEAM_COMPAT_TOOL_PATHS",
                list(tools.into_iter().map(|tool| tool.folder))?,
            ),
            ("STEAM_COMPAT_MOUNTS", list(folders)?),
        ],
    })
}

fn is_flatpak(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str() == "com.valvesoftware.Steam")
}

fn list(paths: impl IntoIterator<Item = PathBuf>) -> Result<OsString, ProtonError> {
    std::env::join_paths(paths).map_err(|error| ProtonError::Unreadable(error.to_string()))
}

/// The folders that the last start of the collection used.
struct Prefix {
    proton: PathBuf,
    steam: PathBuf,
}

impl Prefix {
    fn read(data: &Path) -> Result<Self, ProtonError> {
        let info = read_limited_utf8(&data.join(PREFIX_INFO), MAX_MANIFEST)
            .map_err(|_| ProtonError::NotPrepared)?;
        // Its lines change between versions: some are folders of Proton, and one is Steam.
        let folders = || {
            info.lines()
                .map(Path::new)
                .filter(|path| path.is_absolute())
        };
        let proton = folders()
            .flat_map(Path::ancestors)
            .find(|folder| folder.join("proton").is_file() && folder.join(TOOL_MANIFEST).is_file())
            .ok_or(ProtonError::NotPrepared)?;
        let steam = folders()
            .find(|folder| folder.join("steamapps").is_dir())
            .ok_or(ProtonError::NotPrepared)?;
        Ok(Self {
            proton: proton.to_owned(),
            steam: steam.to_owned(),
        })
    }
}

/// The `steamapps` folders of Steam, starting with the one of the collection.
fn libraries(steam: &Path, collection: &Path) -> Vec<PathBuf> {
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
        .map(|folder| PathBuf::from(folder.path).join("steamapps"));
    let mut libraries = vec![collection.to_owned()];
    for library in std::iter::once(main).chain(others) {
        if library.is_absolute() && library.is_dir() && !libraries.contains(&library) {
            libraries.push(library);
        }
    }
    libraries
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    const GAME: &str = "KINGDOM HEARTS II FINAL MIX.exe";

    /// Steam with Proton, and the collection in another disk.
    struct Deck {
        temp: TempDir,
        root: PathBuf,
    }

    impl Deck {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let deck = Self {
                root: temp.path().join("card/steamapps/common/KH"),
                temp,
            };
            fs::create_dir_all(&deck.root).unwrap();
            deck.write(
                "card/steamapps/appmanifest_2552430.acf",
                &app("2552430", "KH"),
            );
            deck.write(
                "steam/steamapps/libraryfolders.vdf",
                &format!(
                    "\"libraryfolders\"\n{{\n\"0\" {{ \"path\" {} }}\n\"1\" {{ \"path\" {} }}\n}}",
                    quoted(&deck.path("steam")),
                    quoted(&deck.path("card"))
                ),
            );
            let proton = "steam/steamapps/common/Proton 9.0";
            deck.write(&format!("{proton}/proton"), "");
            deck.write(
                &format!("{proton}/toolmanifest.vdf"),
                "\"manifest\" { \"version\" \"2\" \"commandline\" \"/proton %verb%\" \"require_tool_appid\" \"1628350\" }",
            );
            deck.write(
                "steam/steamapps/appmanifest_1628350.acf",
                &app("1628350", "SteamLinuxRuntime_sniper"),
            );
            let container = "steam/steamapps/common/SteamLinuxRuntime_sniper";
            deck.write(&format!("{container}/_v2-entry-point"), "");
            deck.write(
                &format!("{container}/toolmanifest.vdf"),
                "\"manifest\" { \"version\" \"2\" \"commandline\" \"/_v2-entry-point --verb=%verb% --\" }",
            );
            deck.write(
                "card/steamapps/compatdata/2552430/config_info",
                &format!(
                    "9.0-203\n{0}/files/share/fonts/\n{0}/files/lib/\n{0}/files/lib64/\n{1}\n1700000000\n",
                    deck.path(proton).display(),
                    deck.path("steam").display()
                ),
            );
            deck
        }

        fn path(&self, path: &str) -> PathBuf {
            self.temp.path().join(path)
        }

        fn write(&self, path: &str, text: &str) {
            let path = self.path(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn command(&self) -> Result<GameCommand, ProtonError> {
            let cache = self.path("cache");
            proton_command(&self.root, &self.root.join(GAME), &[&cache])
        }
    }

    fn quoted(path: &Path) -> String {
        format!("{:?}", path.to_str().unwrap())
    }

    fn app(id: &str, folder: &str) -> String {
        format!(
            "\"AppState\" {{ \"appid\" \"{id}\" \"installdir\" \"{folder}\" \"buildid\" \"1\" \"StateFlags\" \"4\" }}"
        )
    }

    #[test]
    fn a_game_starts_like_steam_starts_it() {
        let deck = Deck::new();
        let command = deck.command().unwrap();
        let common = deck.path("steam/steamapps/common");
        assert_eq!(
            command.program,
            common.join("SteamLinuxRuntime_sniper/_v2-entry-point")
        );
        let arguments = command.arguments.iter().map(PathBuf::from);
        assert_eq!(
            arguments.collect::<Vec<_>>(),
            [
                PathBuf::from("--verb=waitforexitandrun"),
                PathBuf::from("--"),
                common.join("Proton 9.0/proton"),
                PathBuf::from("waitforexitandrun"),
                deck.root.join(GAME),
            ]
        );
    }

    #[test]
    fn the_game_sees_its_disk_and_the_profile() {
        let deck = Deck::new();
        let command = deck.command().unwrap();
        let value = |name: &str| {
            let variables = command.variables.iter();
            let mut found = variables.filter(|(variable, _)| *variable == name);
            PathBuf::from(&found.next().unwrap().1)
        };
        assert_eq!(value("SteamAppId"), Path::new("2552430"));
        assert_eq!(
            value("STEAM_COMPAT_DATA_PATH"),
            deck.path("card/steamapps/compatdata/2552430")
        );
        assert_eq!(
            value("STEAM_COMPAT_CLIENT_INSTALL_PATH"),
            deck.path("steam")
        );
        let libraries = value("STEAM_COMPAT_LIBRARY_PATHS");
        assert_eq!(
            std::env::split_paths(&libraries).collect::<Vec<_>>(),
            [deck.path("card/steamapps"), deck.path("steam/steamapps")]
        );
        assert_eq!(value("STEAM_COMPAT_MOUNTS"), deck.path("cache"));
    }

    #[test]
    fn a_collection_that_steam_never_opened_is_explained() {
        let deck = Deck::new();
        fs::remove_dir_all(deck.path("card/steamapps/compatdata")).unwrap();
        assert_eq!(deck.command(), Err(ProtonError::NotPrepared));

        // The version of Proton that it used was removed.
        let deck = Deck::new();
        fs::remove_file(deck.path("steam/steamapps/common/Proton 9.0/proton")).unwrap();
        assert_eq!(deck.command(), Err(ProtonError::NotPrepared));

        let deck = Deck::new();
        fs::remove_file(deck.path("steam/steamapps/appmanifest_1628350.acf")).unwrap();
        assert_eq!(deck.command(), Err(ProtonError::NotPrepared));
    }

    #[test]
    fn a_tool_cannot_start_a_program_outside_its_folder() {
        let deck = Deck::new();
        deck.write("steam/steamapps/common/evil", "");
        deck.write(
            "steam/steamapps/common/Proton 9.0/toolmanifest.vdf",
            "\"manifest\" { \"commandline\" \"/../evil %verb%\" }",
        );
        assert_eq!(deck.command(), Err(ProtonError::NotPrepared));
    }

    #[test]
    fn games_from_other_places_are_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let game = temp.path().join(GAME);
        assert_eq!(
            proton_command(temp.path(), &game, &[]),
            Err(ProtonError::NotFromSteam)
        );
        let flatpak = Path::new("/home/deck/.var/app/com.valvesoftware.Steam/data/Steam/KH");
        assert_eq!(
            proton_command(flatpak, &game, &[]),
            Err(ProtonError::Flatpak)
        );
    }
}
