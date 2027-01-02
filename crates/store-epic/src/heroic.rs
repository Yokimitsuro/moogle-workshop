//! On Linux and Mac, Heroic installs the games of Epic. It has a list of them, and what the
//! player chose to run each one: Wine, Proton or CrossOver.

use moogle_domain::{Flatpak, GameCommand, HostPlatform};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::discovery::{Found, canonical_or_original, warning};
use crate::manifest::{LauncherEntry, MetadataError, inspect_entry, product_of, read_json};
use crate::report::{DiscoveryLimits, EpicDiscoveryReport};

const FLATPAK: &str = "com.heroicgameslauncher.hgl";
/// The list of the installed games, and a folder with what Epic says of each one.
const INSTALLED: &str = "legendaryConfig/legendary/installed.json";
const METADATA: &str = "legendaryConfig/legendary/metadata";
/// Starts Proton without Steam. Heroic downloads it.
const UMU: &str = "tools/runtimes/umu/umu_run.py";
/// The same program, when the system has it.
const SYSTEM_UMU: &str = "umu-run";
/// Ends what is still open of the last game before it starts the next one.
const VERB: &str = "waitforexitandrun";
/// The name for a game without special fixes.
const UMU_GAME: &str = "umu-0";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum HeroicError {
    #[error("This collection is not from Heroic")]
    NotFromHeroic,
    #[error("Open this collection once from Heroic, so that Heroic prepares Wine")]
    NotPrepared,
    #[error("The Wine settings of this collection cannot be read: {0}")]
    Unreadable(String),
}

/// Where Heroic keeps its settings: from a package or an AppImage, and from Flatpak.
pub(crate) fn heroic_folders(host: &HostPlatform) -> Vec<PathBuf> {
    let flatpak = |home: PathBuf| home.join(".var/app").join(FLATPAK).join("config/heroic");
    let flatpak = match host {
        HostPlatform::Linux => dirs::home_dir().map(flatpak),
        HostPlatform::MacOs => None,
        HostPlatform::Windows | HostPlatform::Other(_) => return Vec::new(),
    };
    let package = dirs::config_dir().map(|config| config.join("heroic"));
    package.into_iter().chain(flatpak).collect()
}

#[derive(Deserialize)]
struct Installed {
    install_path: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    is_dlc: bool,
}

#[derive(Deserialize)]
struct Metadata {
    metadata: Product,
}

#[derive(Deserialize)]
struct Product {
    #[serde(default)]
    namespace: String,
    #[serde(default)]
    id: String,
}

/// Adds the collections that Heroic has installed.
pub(crate) fn find_in_heroic(
    folder: &Path,
    host: &HostPlatform,
    limits: &DiscoveryLimits,
    found: &mut Found,
    report: &mut EpicDiscoveryReport,
) {
    let list = folder.join(INSTALLED);
    if !list.is_file() {
        return;
    }
    let games = match read_json::<BTreeMap<String, Installed>>(&list, limits.max_manifest_bytes) {
        Ok(games) if games.len() <= limits.max_installations => games,
        Ok(games) => {
            let error = MetadataError::TooManyInstallations {
                actual: games.len(),
                maximum: limits.max_installations,
            };
            report.warnings.push(warning(list, error));
            return;
        }
        Err(error) => {
            report.warnings.push(warning(list, error));
            return;
        }
    };
    report.searched_manifests.push(list);
    for (name, game) in games.into_iter().filter(|(_, game)| !game.is_dlc) {
        if !is_plain(&name) {
            continue;
        }
        let details = folder.join(METADATA).join(format!("{name}.json"));
        // Other games are not interesting, not even when they cannot be read.
        let Ok(Metadata { metadata }) = read_json::<Metadata>(&details, limits.max_manifest_bytes)
        else {
            continue;
        };
        let product = product_of(&details, &metadata.namespace, &game.install_path);
        let Some(product) = product else {
            continue;
        };
        let id = Some(metadata.id).filter(|id| !id.is_empty());
        let entry = LauncherEntry::new(
            game.install_path,
            metadata.namespace,
            id.unwrap_or_else(|| name.clone()),
            name,
            game.version,
        );
        let inspected = inspect_entry(host, &details, product, entry).map(|mut installation| {
            installation.heroic = Some(folder.to_owned());
            installation
        });
        found.add(inspected, &details, report);
    }
}

/// A name that is safe in the path of a file and in an address.
pub(crate) fn is_plain(name: &str) -> bool {
    let is_letter = |letter: u8| letter.is_ascii_alphanumeric() || b"-_.".contains(&letter);
    !name.is_empty() && !name.starts_with('.') && name.bytes().all(is_letter)
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    wine_prefix: Option<String>,
    wine_version: Option<WineVersion>,
    wine_crossover_bottle: Option<String>,
    /// Two ways of making Wine faster. The second one is only for Mac.
    enable_esync: Option<bool>,
    enable_msync: Option<bool>,
    /// Some games need it on the Macs with an Apple processor.
    advertise_avx_for_rosetta: Option<bool>,
    #[serde(rename = "disableUMU")]
    disable_umu: bool,
}

#[derive(Clone, Deserialize)]
struct WineVersion {
    bin: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct GlobalSettings {
    default_settings: Settings,
}

/// Prepares the command that starts `game`, a program inside the collection of `root`.
/// `folders` are other folders that the game has to see.
pub fn heroic_command(
    installed: &EpicDiscoveryReport,
    root: &Path,
    game: &Path,
    folders: &[&Path],
) -> Result<GameCommand, HeroicError> {
    let same = canonical_or_original(root.to_owned());
    let mut games = installed.installations.iter();
    let (heroic, name) = games
        .find(|one| canonical_or_original(one.root.clone()) == same)
        .and_then(|one| Some((one.heroic.as_deref()?, one.app_name.as_str())))
        .ok_or(HeroicError::NotFromHeroic)?;

    let mut own = read_settings::<BTreeMap<String, serde_json::Value>>(
        &heroic.join("GamesConfig").join(format!("{name}.json")),
    )?;
    let own = match own.remove(name) {
        Some(own) => serde_json::from_value(own).map_err(unreadable)?,
        None => Settings::default(),
    };
    let usual = read_settings::<GlobalSettings>(&heroic.join("config.json"))?.default_settings;
    let wine = own.wine_version.or(usual.wine_version);
    let wine = wine.ok_or(HeroicError::NotPrepared)?;
    // Some versions of Heroic write it between quotes.
    let program = PathBuf::from(wine.bin.trim_matches(['\'', '"']));
    if !program.is_absolute() || !program.is_file() {
        return Err(HeroicError::NotPrepared);
    }
    let game = game.as_os_str().to_owned();
    if wine.kind == "crossover" {
        let bottle = own.wine_crossover_bottle.or(usual.wine_crossover_bottle);
        let bottle = bottle.filter(|bottle| !bottle.is_empty());
        return Ok(GameCommand {
            program,
            arguments: vec![game],
            variables: vec![("CX_BOTTLE", bottle.ok_or(HeroicError::NotPrepared)?.into())],
            flatpak: None,
        });
    }
    let prefix = own
        .wine_prefix
        .map(PathBuf::from)
        .filter(|prefix| prefix.is_absolute() && prefix.is_dir())
        .ok_or(HeroicError::NotPrepared)?;

    let is_flatpak = heroic.components().any(|part| part.as_os_str() == FLATPAK);
    let umu = (!own.disable_umu)
        .then(|| find_umu(heroic, is_flatpak))
        .flatten();
    let mut variables = vec![
        ("WINEPREFIX", prefix.clone().into_os_string()),
        ("STEAM_COMPAT_INSTALL_PATH", root.into()),
    ];
    let (program, mut arguments) = match (wine.kind.as_str(), umu) {
        // The second one is the Wine that Apple prepares.
        ("wine" | "toolkit", _) => {
            // They must be the same as the last time, or Wine does not start.
            let avx = own.advertise_avx_for_rosetta;
            let options = [
                ("WINEESYNC", own.enable_esync.or(usual.enable_esync)),
                ("WINEMSYNC", own.enable_msync.or(usual.enable_msync)),
                (
                    "ROSETTA_ADVERTISE_AVX",
                    avx.or(usual.advertise_avx_for_rosetta),
                ),
            ];
            let enabled = options.iter().filter(|(_, value)| *value == Some(true));
            variables.extend(enabled.map(|(name, _)| (*name, "1".into())));
            (program, Vec::new())
        }
        ("proton", Some(umu)) => {
            let proton = program.parent().ok_or(HeroicError::NotPrepared)?;
            variables.extend([
                ("PROTONPATH", proton.into()),
                ("PROTON_VERB", VERB.into()),
                ("GAMEID", UMU_GAME.into()),
                ("STORE", "egs".into()),
            ]);
            (umu, Vec::new())
        }
        ("proton", None) => {
            variables.extend([
                ("STEAM_COMPAT_DATA_PATH", prefix.into()),
                // Proton only wants it to exist.
                ("STEAM_COMPAT_CLIENT_INSTALL_PATH", OsString::new()),
                // Some versions of Proton stop without a number for the game.
                ("SteamAppId", "0".into()),
            ]);
            (program, vec![VERB.into()])
        }
        (other, _) => return Err(HeroicError::Unreadable(other.into())),
    };
    arguments.push(game);
    Ok(GameCommand {
        program,
        arguments,
        variables,
        flatpak: is_flatpak.then(|| Flatpak {
            application: FLATPAK,
            folders: std::iter::once(root)
                .chain(folders.iter().copied())
                .map(Path::to_owned)
                .collect(),
            joins: None,
        }),
    })
}

/// Heroic prefers the one of the system, that an application of Flatpak cannot see.
fn find_umu(heroic: &Path, is_flatpak: bool) -> Option<PathBuf> {
    let system = std::env::var_os("PATH").filter(|_| !is_flatpak);
    let folders = system.iter().flat_map(std::env::split_paths);
    folders
        .map(|folder| folder.join(SYSTEM_UMU))
        .chain([heroic.join(UMU)])
        .find(|umu| umu.is_file())
}

/// A file that does not exist yet has the usual settings.
fn read_settings<T: DeserializeOwned + Default>(path: &Path) -> Result<T, HeroicError> {
    if !path.is_file() {
        return Ok(T::default());
    }
    read_json(path, DiscoveryLimits::default().max_manifest_bytes).map_err(unreadable)
}

fn unreadable(error: impl std::fmt::Display) -> HeroicError {
    HeroicError::Unreadable(error.to_string())
}
