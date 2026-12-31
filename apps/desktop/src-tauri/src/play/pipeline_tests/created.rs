//! Mods made from a folder of the player, from the folder to the game.

use moogle_adapter_pc::KH1_GAME;
use moogle_adapter_unreal_pak::KH3_GAME;
use moogle_domain::{EditionId, GameId};
use moogle_formats_mom_bundle::{Password, decrypt, encrypt};
use moogle_formats_unreal_pak::Pak;
use moogle_library::ModLibrary;
use moogle_mod_creator::{ModDetails, create, create_folder};
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_product_catalog::{CODED_PORT, DAYS_PORT, MELODY, MELODY_FILES};
use moogle_profile_planner::package_record;
use moogle_repository_import::inspect_legacy_archive_with_progress;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

use super::fixture::{Fixture, pe};
use crate::creator::installed::{Installed, Place};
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

/// Makes a mod in the second folder with the files of the first one.
type Maker = fn(&Path, &str, &ModDetails, &Path) -> PathBuf;

fn as_package(files: &Path, game: &str, details: &ModDetails, place: &Path) -> PathBuf {
    let output = place.join("my-mod.khmod");
    create(files, game, None, details, &output, &|_, _, _| true).unwrap();
    output
}

/// Makes a folder with a `mod.yml` and imports it compressed.
fn as_folder(files: &Path, game: &str, details: &ModDetails, place: &Path) -> PathBuf {
    let place = place.join("recipe");
    fs::create_dir(&place).unwrap();
    let made = create_folder(files, game, None, details, &place, &|_, _, _| true);
    let folder = made.unwrap().1.path;
    let zip = place.join("mod.zip");
    let mut archive = zip::ZipWriter::new(File::create(&zip).unwrap());
    let mut files = Vec::new();
    list(&folder, "", &mut files);
    for file in files {
        let contents = fs::read(folder.join(&file)).unwrap();
        archive
            .start_file(file, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&contents).unwrap();
    }
    archive.finish().unwrap();
    let found = inspect_legacy_archive_with_progress(&zip, &place, &|_, _, _| {}).unwrap();
    found.finish(&place, None).unwrap().package_path
}

fn list(root: &Path, folder: &str, files: &mut Vec<String>) {
    for entry in fs::read_dir(root.join(folder)).unwrap() {
        let entry = entry.unwrap();
        let path = format!("{folder}{}", entry.file_name().to_str().unwrap());
        if entry.file_type().unwrap().is_dir() {
            list(root, &format!("{path}/"), files);
        } else {
            files.push(path);
        }
    }
}

/// Plays with a mod of one file and returns the files that changed in the game.
fn play_with(game: &str, edition: &str, root: &Path, file: &str, make: Maker) -> Vec<String> {
    let prepared = prepare_with(game, edition, root, file, make);
    assert!(matches!(prepared, Preparation::Ready));
    changed(root)
}

fn changed(root: &Path) -> Vec<String> {
    let transactions = status(root).unwrap().transactions;
    transactions.into_iter().flat_map(|one| one.files).collect()
}

/// Makes a mod with one file and presses Play.
fn prepare_with(game: &str, edition: &str, root: &Path, file: &str, make: Maker) -> Preparation {
    let files = [(file, "a file of the player")];
    prepare_files(game, edition, root, &files, &[], make)
}

/// Makes a mod with several files, turns on some of its options and presses Play.
fn prepare_files(
    game: &str,
    edition: &str,
    root: &Path,
    files: &[(&str, &str)],
    options: &[&str],
    make: Maker,
) -> Preparation {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("My mod");
    for (file, contents) in files {
        write(&folder, file, contents.as_bytes());
    }
    let output = make(&folder, game, &details(), temp.path());
    play_package(game, edition, root, &output, options)
}

fn details() -> ModDetails {
    ModDetails {
        name: "My mod".into(),
        author: "Player".into(),
        version: "1".into(),
        description: String::new(),
        icon: None,
        groups: BTreeMap::new(),
        needs: Vec::new(),
    }
}

/// Adds a mod to a profile, turns on some of its options and presses Play.
fn play_package(
    game: &str,
    edition: &str,
    root: &Path,
    package: &Path,
    options: &[&str],
) -> Preparation {
    let temp = tempfile::tempdir().unwrap();
    let stage = temp.path().join("stage");
    fs::create_dir(&stage).unwrap();
    let record = package_record(&ModPackage::open(package, &PackageLimits::default()).unwrap());
    let key = record.key.clone();
    let variant = record.variants[0].id.clone();
    let enabled = record.variants[0].options.iter();
    let enabled = enabled.filter(|option| options.contains(&option.name.as_str()));
    let enabled: Vec<_> = enabled.map(|option| option.id.clone()).collect();
    assert_eq!(enabled.len(), options.len());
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
    library.assign_mod(profile, key, variant, 1).unwrap();
    library.set_mod_enabled(profile, &id, true).unwrap();
    for option in enabled {
        library
            .set_mod_option_enabled(profile, &id, &option, true)
            .unwrap();
    }
    let request = Request {
        library: &library,
        profile: Some(profile),
        root,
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
    for make in [as_package, as_folder] {
        let fixture = Fixture::new();
        let changed = play_with(KH1_GAME, edition, &fixture.root, "room0.ard", make);
        assert!(
            changed.iter().any(|file| file.ends_with("kh1_first.pkg")),
            "{changed:?}"
        );
    }
}

#[test]
fn a_file_that_the_collection_does_not_have_needs_panacea() {
    let edition = moogle_adapter_pc::edition_for_game(KH1_GAME).unwrap();
    let fixture = Fixture::new();
    let prepared = prepare_with(KH1_GAME, edition, &fixture.root, "new_room.ard", as_package);
    let Preparation::LuaConsent {
        install_panacea, ..
    } = prepared
    else {
        panic!("the player must accept Panacea first");
    };
    assert!(install_panacea);
}

#[test]
fn a_created_mod_reaches_the_games_with_loose_files() {
    for (game, file, make) in [
        (CODED_PORT, "SD/A1.TXT", as_package as Maker),
        (CODED_PORT, "SD/A1.TXT", as_folder),
        (DAYS_PORT, "characters/roxas.bin", as_package),
        (DAYS_PORT, "characters/roxas.bin", as_folder),
    ] {
        let game_folder = tempfile::tempdir().unwrap();
        let root = game_folder.path();
        write(root, moogle_adapter_ports::program_of(game).unwrap(), &pe());
        let edition = moogle_adapter_ports::edition_for_game(game).unwrap();
        let changed = play_with(game, edition, root, file, make);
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
    let edition = moogle_adapter_unreal_pak::edition_for_game(KH3_GAME).unwrap();
    for make in [as_package, as_folder] {
        let game_folder = tempfile::tempdir().unwrap();
        let root = game_folder.path();
        let game = "KINGDOM HEARTS III";
        fs::create_dir_all(root.join(game).join("Content/Paks")).unwrap();
        let program = format!("{game}/Binaries/Win64/{game}.exe");
        write(root, &program, &pe());
        let changed = play_with(KH3_GAME, edition, root, "voices_P.pak", make);
        assert_eq!(changed.len(), 1);
        let installed = fs::read(root.join(&changed[0])).unwrap();
        assert_eq!(installed, b"a file of the player");
    }
}

#[test]
fn the_files_of_an_unreal_game_are_installed_in_a_pak() {
    let edition = moogle_adapter_unreal_pak::edition_for_game(KH3_GAME).unwrap();
    for make in [as_package, as_folder] {
        let game_folder = tempfile::tempdir().unwrap();
        let root = game_folder.path();
        let game = "KINGDOM HEARTS III";
        fs::create_dir_all(root.join(game).join("Content/Paks")).unwrap();
        let program = format!("{game}/Binaries/Win64/{game}.exe");
        write(root, &program, &pe());
        let file = format!("{game}/Content/Sora/hair.uasset");
        let changed = play_with(KH3_GAME, edition, root, &file, make);
        assert_eq!(changed.len(), 1);
        let pak = Pak::open(&root.join(&changed[0]), None).unwrap();
        let mut contents = Vec::new();
        let entry = &pak.entries()[0];
        assert_eq!(entry.path, file);
        pak.read(entry, &mut contents, &mut |_| true).unwrap();
        assert_eq!(contents, b"a file of the player");
    }
}

#[test]
fn the_files_of_melody_of_memory_are_encrypted_again() {
    let key = "a secret";
    let password = Password::parse(key).unwrap();
    let game_folder = tempfile::tempdir().unwrap();
    let root = game_folder.path();
    write(
        root,
        moogle_adapter_ports::program_of(MELODY).unwrap(),
        &pe(),
    );
    let title = "AssetBundles/scenes/title";
    let target = format!("{MELODY_FILES}/{title}");
    let original = encrypt(b"UnityFS\0title".to_vec(), &password);
    write(root, &target, &original);

    let made = tempfile::tempdir().unwrap();
    let make = |place: Place<'_>, output: &Path| {
        let files = made.path().join("My mod");
        write(&files, title, b"UnityFS\0my title");
        let details = details();
        let installed = Installed::open(MELODY, place, &|_, _, _| true).unwrap();
        installed.with_files(|installed| {
            create(&files, MELODY, installed, &details, output, &|_, _, _| true)
        })
    };
    let place = Place {
        root: Some(root),
        key: None,
    };
    let output = made.path().join("made.khmod");
    let error = make(place, &output).unwrap_err();
    assert_eq!(error.to_string(), "the files of the game need their key");
    let place = Place {
        key: Some(key),
        ..place
    };
    make(place, &output).unwrap();

    let edition = moogle_adapter_ports::edition_for_game(MELODY).unwrap();
    let prepared = play_package(MELODY, edition, root, &output, &[]);
    assert!(matches!(prepared, Preparation::Ready));
    assert_eq!(changed(root).len(), 1);
    let installed = fs::read(root.join(&target)).unwrap();
    assert_eq!(decrypt(installed, &password).unwrap(), b"UnityFS\0my title");
    let job = Job::new("test".into(), true);
    crate::play::restore::restore_originals_for_job(root, &job).unwrap();
    assert_eq!(fs::read(root.join(&target)).unwrap(), original);
}

/// The contents of the files that a mod with options leaves in the game.
fn play_options(game: &str, options: &[&str], files: &[(&str, &str)], make: Maker) -> Vec<String> {
    let game_folder = tempfile::tempdir().unwrap();
    let root = game_folder.path();
    let edition = match moogle_adapter_ports::edition_for_game(game) {
        Some(edition) => {
            write(root, moogle_adapter_ports::program_of(game).unwrap(), &pe());
            edition
        }
        None => {
            let folder = "KINGDOM HEARTS III";
            fs::create_dir_all(root.join(folder).join("Content/Paks")).unwrap();
            let program = format!("{folder}/Binaries/Win64/{folder}.exe");
            write(root, &program, &pe());
            moogle_adapter_unreal_pak::edition_for_game(game).unwrap()
        }
    };
    // What the game had from the last time must not stay.
    for options in [&["Blue"], options] {
        let prepared = prepare_files(game, edition, root, files, options, make);
        assert!(matches!(prepared, Preparation::Ready));
    }
    let mut contents = Vec::new();
    for path in changed(root) {
        // 358/2 Days keeps the mods that are off next to its folder.
        if game == DAYS_PORT && !path.starts_with("mods/") {
            continue;
        }
        let path = root.join(path);
        // 358/2 Days has a folder for each mod.
        let file = if path.is_dir() {
            path.join("characters/roxas.bin")
        } else {
            path
        };
        contents.push(fs::read_to_string(file).unwrap());
    }
    contents.sort();
    contents
}

#[test]
fn the_player_chooses_the_options_of_a_created_mod() {
    for make in [as_package as Maker, as_folder] {
        for (game, file) in [
            (CODED_PORT, "sd/A1.TXT"),
            (DAYS_PORT, "characters/roxas.bin"),
        ] {
            let blue = format!("options/Blue/{file}");
            let green = format!("options/Green/{file}");
            let files = [(file, "red"), (&*blue, "blue"), (&*green, "green")];
            assert_eq!(play_options(game, &[], &files, make), ["red"]);
            assert_eq!(play_options(game, &["Blue"], &files, make), ["blue"]);
            assert_eq!(
                play_options(game, &["Blue", "Green"], &files, make),
                ["green"]
            );
            assert_eq!(play_options(game, &["Blue"], &files[1..], make), ["blue"]);
            assert!(play_options(game, &[], &files[1..], make).is_empty());
        }
        let files = [("a_P.pak", "red"), ("options/Blue/a_P.pak", "blue")];
        assert_eq!(play_options(KH3_GAME, &[], &files, make), ["red"]);
        assert_eq!(
            play_options(KH3_GAME, &["Blue"], &files, make),
            ["blue", "red"]
        );
        assert!(play_options(KH3_GAME, &[], &files[1..], make).is_empty());
    }
}

#[test]
fn the_options_change_the_packages_of_the_collections() {
    let edition = moogle_adapter_pc::edition_for_game(KH1_GAME).unwrap();
    for make in [as_package as Maker, as_folder] {
        for (files, options, is_changed) in [
            (
                &[("room0.ard", "red"), ("options/Blue/room0.ard", "blue")][..],
                &["Blue"][..],
                true,
            ),
            (&[("options/Blue/room0.ard", "blue")], &["Blue"], true),
            (&[("options/Blue/room0.ard", "blue")], &[], false),
        ] {
            let fixture = Fixture::new();
            let root = &fixture.root;
            let prepared = prepare_files(KH1_GAME, edition, root, files, options, make);
            assert!(matches!(prepared, Preparation::Ready));
            let changed = changed(root);
            let has_package = changed.iter().any(|file| file.ends_with("kh1_first.pkg"));
            assert_eq!(has_package, is_changed, "{changed:?}");
        }
    }
}
