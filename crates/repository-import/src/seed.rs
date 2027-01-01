//! The seeds of Archipelago: mods with the items of one player, made for one game.

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use zip::ZipArchive;

use crate::error::ImportError;
use crate::manifest::{LegacyDependency, LegacyManifest};

/// What Archipelago writes in every seed.
const DETAILS: &str = "archipelago.json";
const MAX_DETAILS_BYTES: u64 = 64 * 1024;
const MAX_SEED_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PLAYERS: usize = 256;

/// The player of a seed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seed {
    pub player: String,
}

/// A game with seeds, and the mods that they need.
struct Randomizer {
    /// The name in Archipelago.
    name: &'static str,
    game: &'static str,
    /// The first one goes below the others, and the seed goes above all of them.
    mods: &'static [Companion],
}

struct Companion {
    name: &'static str,
    /// Its page, when it is not in GitHub.
    url: Option<&'static str>,
}

const fn github(name: &'static str) -> Companion {
    Companion { name, url: None }
}

const RANDOMIZERS: [Randomizer; 3] = [
    Randomizer {
        name: "Kingdom Hearts 2",
        game: "kh2",
        mods: &[
            github("KH2FM-Mods-Num/GoA-ROM-Edition"),
            Companion {
                name: "TopazTK/KH2-ArchipelagoEnablers",
                url: Some("https://codeberg.org/TopazTK/KH2-ArchipelagoEnablers"),
            },
            github("JaredWeakStrike/APCompanion"),
        ],
    },
    Randomizer {
        name: "Kingdom Hearts",
        game: "kh1",
        mods: &[
            github("gaithern/KH1-LUA-LIBRARY"),
            github("gaithern/KH1-RANDOMIZER"),
        ],
    },
    Randomizer {
        name: "Kingdom Hearts Birth by Sleep",
        game: "bbs",
        mods: &[github("gaithern/KH-BBS-AP-LUA")],
    },
];

/// The part of [`DETAILS`] that is used.
#[derive(Deserialize)]
struct Details {
    game: String,
    player_name: String,
}

impl Details {
    /// `None` when they are not of a seed that can be used here.
    fn read(file: impl Read) -> Option<(Self, &'static Randomizer)> {
        let details: Self = serde_json::from_reader(file.take(MAX_DETAILS_BYTES)).ok()?;
        let mut known = RANDOMIZERS.iter();
        let randomizer = known.find(|known| known.name == details.game)?;
        Some((details, randomizer))
    }
}

/// Completes the `mod.yml` of a seed, which does not say its game or the mods that it needs.
pub(crate) fn complete(
    root: &Path,
    manifest: &mut LegacyManifest,
) -> Result<Option<Seed>, ImportError> {
    let path = root.join(DETAILS);
    if !fs::symlink_metadata(&path).is_ok_and(|file| file.is_file()) {
        return Ok(None);
    }
    let Some((details, randomizer)) = Details::read(File::open(&path)?) else {
        return Ok(None);
    };
    manifest.game.get_or_insert(randomizer.game.to_owned());
    let mods = randomizer.mods.iter().map(|needed| LegacyDependency {
        name: needed.name.to_owned(),
        url: needed.url,
        is_optional: true,
    });
    manifest.dependencies.get_or_insert(mods.collect());
    let player = details.player_name.chars().filter(|it| !it.is_control());
    Ok(Some(Seed {
        player: player.take(64).collect::<String>().trim().to_owned(),
    }))
}

/// The seed inside the file of a whole game, which has one for each player. `None` when the file
/// is not one of them.
pub(crate) fn find_inside(file: &File, folder: &Path) -> Result<Option<File>, ImportError> {
    let mut archive = ZipArchive::new(file)?;
    let is_mod = |name: &str| {
        let name = name.rsplit('/').next().unwrap_or(name);
        name.eq_ignore_ascii_case("mod.yml")
    };
    if archive.file_names().any(is_mod) {
        return Ok(None);
    }
    if let Ok(details) = archive.by_name(DETAILS)
        && Details::read(details).is_some()
    {
        return Err(ImportError::SeedWithoutMod);
    }
    let is_zip = |name: &&str| name.to_ascii_lowercase().ends_with(".zip");
    let names = archive.file_names().filter(is_zip).map(str::to_owned);
    let names = names.take(MAX_PLAYERS).collect::<Vec<_>>();
    let mut found = None;
    for name in names {
        let entry = archive.by_name(&name)?;
        if entry.size() > MAX_SEED_BYTES {
            continue;
        }
        let mut seed = tempfile::tempfile_in(folder)?;
        io::copy(&mut entry.take(MAX_SEED_BYTES), &mut seed)?;
        if is_seed(&mut seed) && found.replace(seed).is_some() {
            return Err(ImportError::SeveralSeeds);
        }
    }
    Ok(found)
}

fn is_seed(file: &mut File) -> bool {
    let has_details = ZipArchive::new(&*file).is_ok_and(|mut archive| {
        let details = archive.by_name(DETAILS);
        details.is_ok_and(|details| Details::read(details).is_some())
    });
    has_details && file.seek(SeekFrom::Start(0)).is_ok()
}
