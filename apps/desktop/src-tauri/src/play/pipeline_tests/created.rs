//! Mods made from a folder of the player, from the folder to the game.

use moogle_adapter_pc::KH1_GAME;
use moogle_adapter_unreal_pak::KH3_GAME;
use moogle_domain::{EditionId, GameId};
use moogle_library::ModLibrary;
use moogle_mod_creator::{ModDetails, create};
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_product_catalog::{CODED_PORT, DAYS_PORT};
use moogle_profile_planner::package_record;
use std::fs;
use std::path::Path;

use super::fixture::{Fixture, pe};
use crate::library::storage::PreparedFolders;
use crate::play::apply::{Preparation, Request};
use crate::play::jobs::Job;
use crate::play::launch::prepare_for_play;
use crate::play::status::status;

fn write(root: &Path, file: &str, bytes: &[u8]) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// Plays with a mod of one file and returns the files that changed in the game.
fn play_with(game: &str, edition: &str, root: &Path, file: &str) -> Vec<String> {
    let prepared = prepare_with(game, edition, root, file);
    assert!(matches!(prepared, Preparation::Ready));
    let transactions = status(root).unwrap().transactions;
    transactions.into_iter().flat_map(|one| one.files).collect()
}

/// Makes a mod with one file and presses Play.
fn prepare_with(game: &str, edition: &str, root: &Path, file: &str) -> Preparation {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("My mod");
    let stage = temp.path().join("stage");
    fs::create_dir(&stage).unwrap();
    write(&folder, file, b"a file of the player");
    let details = ModDetails {
        name: "My mod".into(),
        author: "Player".into(),
        version: "1".into(),
        description: String::new(),
        icon: None,
    };
    let output = temp.path().join("my-mod.khmod");
    create(&folder, game, None, &details, &output, &|_, _, _| true).unwrap();
    let record = package_record(&ModPackage::open(&output, &PackageLimits::default()).unwrap());
    let key = record.key.clone();
    let mut library = ModLibrary::default();
    library.import_package(record).unwrap();
    let profile = library
        .create_game_profile(
            "Created",
            EditionId::new(edition).unwrap(),
            GameId::new(game).unwrap(),
        )
        .unwrap();
    let id = key.mod_id.clone();
    library.assign_mod(profile, key, "files", 1).unwrap();
    library.set_mod_enabled(profile, &id, true).unwrap();
    let request = Request {
        library: &library,
        profile: Some(profile),
        root,
        language: "dt",
        stage: &stage,
        prepared: &PreparedFolders {
            current: temp.path().join("prepared"),
            old: Vec::new(),
        },
        job: &Job::new("test".into(), true),
        prefer_direct_overlays: false,
        consent: None,
        approved: None,
    };
    prepare_for_play(&request, game, &mut || Ok(())).unwrap()
}

#[test]
fn a_created_mod_changes_the_packages_of_the_collections() {
    let edition = moogle_adapter_pc::edition_for_game(KH1_GAME).unwrap();
    let fixture = Fixture::new();
    let changed = play_with(KH1_GAME, edition, &fixture.root, "room0.ard");
    assert!(
        changed.iter().any(|file| file.ends_with("kh1_first.pkg")),
        "{changed:?}"
    );
}

#[test]
fn a_file_that_the_collection_does_not_have_needs_panacea() {
    let edition = moogle_adapter_pc::edition_for_game(KH1_GAME).unwrap();
    let fixture = Fixture::new();
    let prepared = prepare_with(KH1_GAME, edition, &fixture.root, "new_room.ard");
    let Preparation::LuaConsent {
        install_panacea, ..
    } = prepared
    else {
        panic!("the player must accept Panacea first");
    };
    assert!(install_panacea);
}

#[test]
fn a_created_mod_reaches_the_ports() {
    for (game, file) in [
        (CODED_PORT, "SD/A1.TXT"),
        (DAYS_PORT, "characters/roxas.bin"),
    ] {
        let game_folder = tempfile::tempdir().unwrap();
        let root = game_folder.path();
        write(root, moogle_adapter_ports::program_of(game).unwrap(), &pe());
        let edition = moogle_adapter_ports::edition_for_game(game).unwrap();
        let changed = play_with(game, edition, root, file);
        // 358/2 Days has a folder for each mod.
        let installed = match game {
            DAYS_PORT => root.join(&changed[0]).join(file),
            _ => root.join(&changed[0]),
        };
        assert_eq!(fs::read(installed).unwrap(), b"a file of the player");
    }
}

#[test]
fn a_created_mod_installs_its_paks() {
    let game_folder = tempfile::tempdir().unwrap();
    let root = game_folder.path();
    let game = "KINGDOM HEARTS III";
    fs::create_dir_all(root.join(game).join("Content/Paks")).unwrap();
    let program = format!("{game}/Binaries/Win64/{game}.exe");
    write(root, &program, &pe());
    let edition = moogle_adapter_unreal_pak::edition_for_game(KH3_GAME).unwrap();
    let changed = play_with(KH3_GAME, edition, root, "voices_P.pak");
    assert_eq!(changed.len(), 1);
    let installed = fs::read(root.join(&changed[0])).unwrap();
    assert_eq!(installed, b"a file of the player");
}
