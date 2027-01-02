//! Profiles of the DS games with mods, on a made-up ROM.

use moogle_domain::{EditionId, GameId, ProfileId};
use moogle_library::ModLibrary;
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_product_catalog::{DAYS_DS, DS_EDITION, RECODED_DS};
use moogle_profile_planner::package_record;
use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::io::Write as _;
use std::path::PathBuf;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

use super::mods::{Played, prepare};
use super::saves::find;
use super::tests::job;
use crate::library::storage::Storage;

/// A ROM with only one file, `a.bin`.
fn rom() -> Vec<u8> {
    let mut rom = vec![0xff; 0x2000];
    rom[..0x200].fill(0);
    rom[..0x10].copy_from_slice(b"MOOGLE TEST YKGP");
    let names = b"\x08\0\0\0\0\0\x01\0\x05a.bin\0";
    rom[0x400..0x400 + names.len()].copy_from_slice(names);
    let mut put = |position: usize, number: u32| {
        rom[position..position + 4].copy_from_slice(&number.to_le_bytes());
    };
    put(0x40, 0x400);
    put(0x44, names.len() as u32);
    put(0x48, 0x600);
    put(0x4c, 8);
    put(0x80, 0xa00);
    put(0x600, 0x800);
    put(0x604, 0xa00);
    rom
}

struct Fixture {
    temp: TempDir,
    library: ModLibrary,
    profile: ProfileId,
    storage: Storage,
}

impl Fixture {
    fn new() -> Self {
        Self::of(DAYS_DS)
    }

    /// The profile has a mod for `a.bin`, already turned on.
    fn of(game: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let folder = |name: &str| {
            let folder = temp.path().join(name);
            fs::create_dir(&folder).unwrap();
            folder
        };
        fs::write(folder("roms").join("days.nds"), rom()).unwrap();
        fs::write(temp.path().join("roms/days.sav"), b"player").unwrap();
        folder("emulator");
        let storage = Storage::open(folder("data"), folder("cache"));
        let package = temp.path().join("mod.khmod");
        write_mod(&package, game, b"modded");
        let record =
            package_record(&ModPackage::open(&package, &PackageLimits::default()).unwrap());
        let mut library = ModLibrary::default();
        library.import_package(record.clone()).unwrap();
        let edition = EditionId::new(DS_EDITION).unwrap();
        let game = GameId::new(game).unwrap();
        let profile = library.create_game_profile("Mods", edition, game).unwrap();
        library
            .append_mod(profile, record.key.clone(), "ds")
            .unwrap();
        library
            .set_mod_enabled(profile, &record.key.mod_id, true)
            .unwrap();
        Self {
            temp,
            library,
            profile,
            storage,
        }
    }

    fn original(&self) -> PathBuf {
        self.temp.path().join("roms/days.nds")
    }

    fn play(&self, game: &str) -> Result<PathBuf, String> {
        let played = Played {
            profile: &self.profile.to_string(),
            game,
            original: &self.original(),
            emulator: &self.temp.path().join("emulator"),
        };
        prepare(&self.library, &self.storage, &job(false), &played)
    }
}

fn write_mod(path: &std::path::Path, game: &str, content: &[u8]) {
    let manifest = format!(
        r#"format_version = 1
id = "author.mod"
name = "A mod"
version = "1.0.0"
authors = ["Author"]

[[variants]]
id = "ds"
games = ["{game}"]
editions = ["{DS_EDITION}"]

[[variants.operations]]
kind = "replace"
source = "content/a.bin"
size = {}
sha256 = "{:x}"
target = {{ path = "A.bin" }}
"#,
        content.len(),
        Sha256::digest(content)
    );
    let mut archive = zip::ZipWriter::new(File::create(path).unwrap());
    for (name, bytes) in [
        ("khmod.toml", manifest.as_bytes()),
        ("content/a.bin", content),
    ] {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap();
}

#[test]
fn a_profile_with_mods_plays_a_copy_with_its_own_saved_game() {
    let f = Fixture::new();
    let copy = f.play(DAYS_DS).unwrap();
    assert_eq!(copy.parent(), Some(f.storage.ds_games().as_path()));
    assert_eq!(&fs::read(&copy).unwrap()[0x800..0x806], b"modded");
    assert_eq!(fs::read(f.original()).unwrap(), rom());
    let save = copy.with_extension("sav");
    assert_eq!(fs::read(&save).unwrap(), b"player");

    fs::write(&save, b"profile").unwrap();
    assert_eq!(f.play(DAYS_DS).unwrap(), copy);
    assert_eq!(fs::read(&save).unwrap(), b"profile");
    let original = f.original().with_extension("sav");
    assert_eq!(fs::read(original).unwrap(), b"player");
}

#[test]
fn recoded_also_plays_with_mods() {
    let f = Fixture::of(RECODED_DS);
    let copy = f.play(RECODED_DS).unwrap();
    assert_eq!(&fs::read(&copy).unwrap()[0x800..0x806], b"modded");
    let name = copy.file_name().unwrap().to_str().unwrap();
    assert!(name.starts_with("recoded-"));
}

#[test]
fn a_profile_without_mods_plays_the_rom_of_the_player() {
    let mut f = Fixture::new();
    let key = f.library.packages[0].key.clone();
    f.library
        .set_mod_enabled(f.profile, &key.mod_id, false)
        .unwrap();
    assert_eq!(f.play(DAYS_DS).unwrap(), f.original());
    assert!(!f.storage.ds_games().exists());
}

#[test]
fn a_profile_is_only_for_its_game() {
    let f = Fixture::new();
    assert!(f.play(RECODED_DS).unwrap_err().contains("edition"));
}

#[test]
fn the_saved_games_can_be_in_the_folder_chosen_in_the_emulator() {
    let f = Fixture::new();
    let saves = f.temp.path().join("emulator/saves");
    fs::create_dir(&saves).unwrap();
    fs::write(saves.join("days.sav"), b"chosen").unwrap();
    fs::write(
        f.temp.path().join("emulator/melonDS.toml"),
        "LastROMFolder = \"\"\n[Instance0]\nSaveFilePath = \"saves\"\n",
    )
    .unwrap();
    let copy = f.play(DAYS_DS).unwrap();
    let name = copy.with_extension("sav");
    assert!(!name.exists());
    let save = saves.join(name.file_name().unwrap());
    assert_eq!(fs::read(save).unwrap(), b"chosen");
}

#[test]
fn the_saved_games_of_the_player_and_of_the_profiles_are_found() {
    let f = Fixture::new();
    let emulator = f.temp.path().join("emulator");
    let find = || {
        let roms = vec![(DAYS_DS, f.original())];
        find(&f.library, &f.storage, &emulator, roms)
    };
    // The profile has none until it is played.
    let found = find();
    let [own] = &found[..] else {
        panic!("only the player has one: {found:?}");
    };
    assert_eq!((own.game, own.profile.as_deref()), (DAYS_DS, None));
    assert_eq!(fs::read(&own.file).unwrap(), b"player");

    let copy = f.play(DAYS_DS).unwrap();
    let found = find();
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].profile.as_deref(), Some("Mods"));
    assert_eq!(found[1].file, copy.with_extension("sav"));
}
