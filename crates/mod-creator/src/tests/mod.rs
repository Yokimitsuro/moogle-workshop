mod folders;
mod options;
mod published;

use moogle_domain::{AssetTarget, PatchAction};
use moogle_extraction::extraction_date;
use moogle_formats_unreal_pak::Pak;
use moogle_mod_package::{ModManifest, ModPackage, PackageLimits};
use moogle_product_catalog::{CODED_PORT, DAYS_PORT, MELODY, MELODY_FILES};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use crate::game::Kind;
use crate::{Error, FolderReview, GameFiles, ModDetails, Progress, create, review};

const KH2: &str = "kh2-final-mix";
const KH3: &str = "kh3-remind";

/// A game that has these files.
struct Installed(&'static [&'static str]);

impl GameFiles for Installed {
    fn find(&self, path: &str) -> Option<String> {
        let found = self.0.iter().find(|name| name.eq_ignore_ascii_case(path));
        found.map(ToString::to_string)
    }

    /// The files of this game say "original".
    fn compare(&self, files: &[(&str, &Path)], progress: Progress<'_>) -> Option<Vec<bool>> {
        let is_same = |file: &Path| fs::read(file).unwrap() == b"original";
        progress("comparing", 0, files.len() as u64)
            .then(|| files.iter().map(|(_, file)| is_same(file)).collect())
    }
}

const GAME: Installed = Installed(&[
    "obj/P_EX100.mdlx",
    "msg/us/sys.bar",
    "00battle.bin",
    "remastered/obj/P_EX100.mdlx/-0.dds",
]);

/// The mods of Melody of Memory need its files.
fn needed_for(game: &str) -> Option<&'static dyn GameFiles> {
    (game == MELODY).then_some(&GAME)
}

fn folder(files: &[&str]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    for file in files {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Two PAK files with the same contents are the same one.
        fs::write(path, format!("contents of {file}")).unwrap();
    }
    folder
}

fn look_at(folder: &Path, game: &str) -> FolderReview {
    review(folder, game, None, &|_, _, _| true).unwrap()
}

fn look(folder: &TempDir, game: &str, installed: Option<&dyn GameFiles>) -> FolderReview {
    review(folder.path(), game, installed, &|_, _, _| true).unwrap()
}

fn details() -> ModDetails {
    ModDetails {
        name: " My mod ".into(),
        author: "Ana".into(),
        version: "1.2".into(),
        description: "Two\nlines".into(),
        icon: None,
        groups: BTreeMap::new(),
        needs: Vec::new(),
    }
}

fn png() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bytes.extend(16_u32.to_be_bytes());
    bytes.extend(16_u32.to_be_bytes());
    bytes.resize(64, 0);
    bytes
}

/// The mod, and what its list says.
fn made(folder: &TempDir, game: &str, details: &ModDetails) -> (ModPackage, ModManifest) {
    let output = folder.path().join("made.khmod");
    let installed = needed_for(game);
    create(
        folder.path(),
        game,
        installed,
        details,
        &output,
        &|_, _, _| true,
    )
    .unwrap();
    let package = ModPackage::open(output, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let manifest = package.manifest().clone();
    (package, manifest)
}

fn changed_paths(manifest: &ModManifest) -> Vec<String> {
    let operations = manifest.variants[0].operations.iter();
    operations
        .map(|operation| path_of(&operation.target()))
        .collect()
}

fn path_of(target: &AssetTarget) -> String {
    match target {
        AssetTarget::Path(path) => path.to_string(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn files_go_where_the_game_has_them() {
    let expected = ["obj/P_EX100.mdlx", "remastered/obj/P_EX100.mdlx/-0.dds"];
    for files in [
        ["obj/P_EX100.mdlx", "remastered/obj/P_EX100.mdlx/-0.dds"],
        ["OBJ/p_ex100.mdlx", "Remastered/obj/p_ex100.mdlx/-0.DDS"],
        [
            "kh2_first/original/obj/P_EX100.mdlx",
            "kh2_first/remastered/obj/P_EX100.mdlx/-0.dds",
        ],
        [
            "My mod/files/obj/P_EX100.mdlx",
            "remastered/obj/P_EX100.mdlx/-0.dds",
        ],
    ] {
        let mut found = look(&folder(&files), KH2, Some(&GAME));
        found.part.files.sort();
        assert_eq!(found.part.files, expected, "{files:?}");
        assert!(found.part.unknown.is_empty() && found.part.left_out.is_empty());
    }
}

#[test]
fn what_the_game_does_not_use_stays_out() {
    let folder = folder(&[
        "00battle.bin",
        "camera.lua",
        "icon.png",
        "mod.yml",
        "obj/new.mdlx",
        "obj/player.psd",
        "obj/niño.mdlx",
        "scripts/readme.txt",
        "Thumbs.db",
        ".git/config",
    ]);
    fs::write(folder.path().join("obj/empty.mdlx"), b"").unwrap();
    let found = look(&folder, KH2, Some(&GAME));
    assert_eq!(
        found.part.files,
        ["00battle.bin", "scripts/camera.lua", "obj/new.mdlx"]
    );
    assert_eq!(found.part.unknown, ["obj/new.mdlx"]);
    assert!(found.runs_code);
    let mut left_out = found.part.left_out;
    left_out.sort();
    assert_eq!(
        left_out,
        [
            "icon.png",
            "mod.yml",
            "obj/empty.mdlx",
            "obj/niño.mdlx",
            "obj/player.psd",
            "scripts/readme.txt",
        ]
    );
    // Without the game, nothing is said about the files that it does not have.
    assert!(look(&folder, KH2, None).part.unknown.is_empty());
}

#[test]
fn an_old_copy_next_to_the_mod_is_not_the_mod() {
    let folder = folder(&["msg/us/sys.bar", "old/obj/P_EX100.mdlx", "old/00battle.bin"]);
    let found = look(&folder, KH2, Some(&GAME));
    assert_eq!(found.part.files[0], "msg/us/sys.bar");
    assert_eq!(
        found.part.unknown,
        ["old/00battle.bin", "old/obj/P_EX100.mdlx"]
    );
}

#[test]
fn two_files_for_the_same_place_are_told() {
    let folder = folder(&["kh2_first/original/a.bin", "kh2_second/original/A.bin"]);
    let found = look(&folder, KH2, None);
    assert_eq!(found.part.files, ["a.bin"]);
    assert_eq!(found.part.repeated, ["kh2_second/original/A.bin"]);
}

#[test]
fn the_mod_has_the_files_and_the_text_of_the_author() {
    let folder = folder(&["obj/P_EX100.mdlx"]);
    let icon = folder.path().join("Icon.png");
    fs::write(&icon, png()).unwrap();
    let found = look(&folder, KH2, None);
    assert!(found.icon.is_some() && found.part.left_out.is_empty());
    let details = ModDetails {
        icon: Some(icon),
        ..details()
    };
    let (package, manifest) = made(&folder, KH2, &details);
    assert_eq!(manifest.name, "My mod");
    assert_eq!(manifest.authors, ["Ana"]);
    assert_eq!(manifest.version.to_string(), "1.2.0");
    assert_eq!(manifest.description.as_deref(), Some("Two\nlines"));
    assert_eq!(changed_paths(&manifest), ["obj/P_EX100.mdlx"]);
    let PatchAction::Replace(content) = manifest.variants[0].operations[0].action(&manifest.id)
    else {
        panic!("a whole file replaces the one of the game");
    };
    let mut written = Vec::new();
    package.copy_content_to(&content, &mut written).unwrap();
    assert_eq!(written, b"contents of obj/P_EX100.mdlx");
    assert_eq!(
        package.presentation(false).unwrap().icon.unwrap().bytes,
        png()
    );
    drop(package);
    // The mod that was made before does not go inside the next one.
    let (_, again) = made(&folder, KH2, &details);
    assert_eq!(again.variants, manifest.variants);
    assert_eq!(again.id, manifest.id);
}

#[test]
fn the_pak_files_keep_their_order() {
    let folder = folder(&["b.pak", "a.pak", "extra/c.PAK", "notes.txt"]);
    let found = look(&folder, KH3, None);
    assert_eq!(found.part.files, ["a.pak", "b.pak", "extra/c.PAK"]);
    assert_eq!(found.part.left_out, ["notes.txt"]);
    let (_, manifest) = made(&folder, KH3, &details());
    assert_eq!(manifest.variants[0].editions[0].as_str(), "pc-kh3-remind");
    let operations = &manifest.variants[0].operations;
    for (operation, path) in operations.iter().zip(changed_paths(&manifest)) {
        let PatchAction::Add(content) = operation.action(&manifest.id) else {
            panic!("a PAK is a new file");
        };
        assert_eq!(path, format!("unreal-pak/{}.pak", content.digest.to_hex()));
    }
    fs::copy(folder.path().join("a.pak"), folder.path().join("z.pak")).unwrap();
    let output = folder.path().join("made.khmod");
    let error = create(folder.path(), KH3, None, &details(), &output, &|_, _, _| {
        true
    });
    assert!(matches!(error, Err(Error::SamePak(name)) if name == "z.pak"));
}

#[test]
fn mods_of_the_ports_use_their_own_folders() {
    let days = folder(&["mods/Cloud/characters/cloud/a.bin", "mods/Cloud/setup.exe"]);
    let ini = "name = Cloud Strife\nauthor = Eva\n";
    fs::write(days.path().join("mods/Cloud/mod.ini"), ini).unwrap();
    let found = look(&days, DAYS_PORT, None);
    assert_eq!(found.name, "Cloud Strife");
    assert_eq!(found.author.as_deref(), Some("Eva"));
    assert_eq!(found.part.files, ["characters/cloud/a.bin", "mod.ini"]);
    assert_eq!(found.part.left_out, ["mods/Cloud/setup.exe"]);
    let (_, manifest) = made(&days, DAYS_PORT, &details());
    let paths = changed_paths(&manifest);
    assert!(paths[0].starts_with("mods/My mod (Moogle "), "{paths:?}");
    assert!(paths[0].ends_with(")/characters/cloud/a.bin"), "{paths:?}");

    let coded = folder(&["Ventus/SD/A1.TXT", "Ventus/sd/NEW.TXT", "Ventus/leeme.txt"]);
    let found = look(&coded, CODED_PORT, None);
    assert_eq!(found.part.files, ["sd/A1.TXT", "sd/NEW.TXT"]);
    assert_eq!(found.part.left_out, ["Ventus/leeme.txt"]);

    let several = folder(&["mods/Cloud/mod.ini", "mods/Sephiroth/mod.ini"]);
    let result = review(several.path(), DAYS_PORT, None, &|_, _, _| true);
    assert!(matches!(result, Err(Error::SeveralMods)));
}

fn try_to_make(folder: &Path, game: &str, details: &ModDetails, output: &Path) -> Error {
    create(folder, game, None, details, output, &|_, _, _| true).unwrap_err()
}

#[test]
fn a_mod_that_cannot_be_made_leaves_nothing() {
    let empty = folder(&["readme.md"]);
    let good = folder(&["obj/a.bin"]);
    let place = tempfile::tempdir().unwrap();
    let output = place.path().join("made.khmod");
    let error = try_to_make(empty.path(), KH2, &details(), &output);
    assert!(matches!(error, Error::NoFiles));
    let missing = PathBuf::from("missing");
    let error = try_to_make(&missing, KH2, &details(), &output);
    assert!(matches!(error, Error::NoFolder));
    let error = try_to_make(good.path(), "kh-recoded", &details(), &output);
    assert!(matches!(error, Error::UnknownGame));
    let without_name = ModDetails {
        name: "  ".into(),
        ..details()
    };
    let error = try_to_make(good.path(), KH2, &without_name, &output);
    assert!(matches!(error, Error::MissingText));
    let with_text = ModDetails {
        version: "new".into(),
        ..details()
    };
    let error = try_to_make(good.path(), KH2, &with_text, &output);
    assert!(matches!(error, Error::Version));
    let with_other_file = ModDetails {
        icon: Some(good.path().join("obj/a.bin")),
        ..details()
    };
    let error = try_to_make(good.path(), KH2, &with_other_file, &output);
    assert!(matches!(error, Error::Icon));

    let steps = Cell::new(0);
    let cancel_when_packing = |stage: &str, _, _| {
        steps.set(steps.get() + 1);
        stage != "packing"
    };
    let result = create(
        good.path(),
        KH2,
        None,
        &details(),
        &output,
        &cancel_when_packing,
    );
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(steps.get() > 1);
    assert_eq!(fs::read_dir(place.path()).unwrap().count(), 0);
}

#[test]
fn only_the_changed_files_are_part_of_the_mod() {
    let folder = folder(&[
        "obj/P_EX100.mdlx",
        "msg/us/sys.bar",
        "00battle.bin",
        "notes.txt",
    ]);
    let write = |file: &str, contents: &str, date: Option<&str>| {
        let path = folder.path().join(file);
        fs::write(&path, contents).unwrap();
        if let Some(date) = date {
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(extraction_date(date)).unwrap();
        }
    };
    // Its date says that nobody has touched it since it was extracted.
    write("00battle.bin", "extracted", Some("00battle.bin"));
    // Saved again without changes.
    write("obj/P_EX100.mdlx", "original", None);
    let review = look(&folder, KH2, Some(&GAME));
    assert_eq!(review.part.files, ["msg/us/sys.bar"]);
    assert_eq!(review.part.unchanged, 2);
    assert_eq!(review.part.left_out, ["notes.txt"]);

    // A copy of another file of the game keeps the date of that one.
    write(
        "obj/P_EX100.mdlx",
        "another model",
        Some("obj/P_EX110.mdlx"),
    );
    let review = look(&folder, KH2, Some(&GAME));
    assert_eq!(review.part.files, ["msg/us/sys.bar", "obj/P_EX100.mdlx"]);

    let stopped = |stage: &str, _, _| stage != "comparing";
    let result = crate::review(folder.path(), KH2, Some(&GAME), &stopped);
    assert!(matches!(result, Err(Error::Cancelled)));
}

#[test]
fn a_mod_does_not_have_the_name_of_the_game() {
    let folder = folder(&[
        "KINGDOM HEARTS II FINAL MIX/00battle.bin",
        "Halloween/00battle.bin",
    ]);
    let name_in = |name: &str| {
        let folder = folder.path().join(name);
        review(&folder, KH2, None, &|_, _, _| true).unwrap().name
    };
    assert_eq!(name_in("KINGDOM HEARTS II FINAL MIX"), "");
    assert_eq!(name_in("Halloween"), "Halloween");
}

#[test]
fn the_files_of_an_unreal_game_go_in_a_new_pak() {
    let folder = folder(&[
        "KINGDOM HEARTS III/Content/Sora/hair.uasset",
        "KINGDOM HEARTS III/Content/Sora/hair.uexp",
        "KINGDOM HEARTS III/Content/Sora/hair.psd",
        "KINGDOM HEARTS III/Content/Sora/shoes.uasset",
        "own.pak",
        "readme.txt",
    ]);
    for file in ["hair.uasset", "shoes.uasset"] {
        let path = format!("KINGDOM HEARTS III/Content/Sora/{file}");
        let file = fs::File::options()
            .write(true)
            .open(folder.path().join(&path))
            .unwrap();
        file.set_modified(extraction_date(&path)).unwrap();
    }
    let found = look(&folder, KH3, None);
    let hair = [
        "KINGDOM HEARTS III/Content/Sora/hair.uexp",
        "KINGDOM HEARTS III/Content/Sora/hair.uasset",
    ];
    assert_eq!(found.part.files, [hair[0], "own.pak", hair[1]]);
    assert_eq!(found.part.unchanged, 1);
    assert_eq!(
        found.part.left_out,
        ["KINGDOM HEARTS III/Content/Sora/hair.psd", "readme.txt"]
    );

    let (package, manifest) = made(&folder, KH3, &details());
    let operations = &manifest.variants[0].operations;
    assert_eq!(operations.len(), 2);
    let PatchAction::Add(content) = operations[1].action(&manifest.id) else {
        panic!("a PAK is a new file");
    };
    let mut written = Vec::new();
    package.copy_content_to(&content, &mut written).unwrap();
    let pak = folder.path().join("again");
    fs::write(&pak, written).unwrap();
    let pak = Pak::open(&pak, None).unwrap();
    let names: Vec<_> = pak.entries().iter().map(|entry| &entry.path).collect();
    assert_eq!(names, hair);
    let mut text = Vec::new();
    pak.read(&pak.entries()[0], &mut text, &mut |_| true)
        .unwrap();
    assert_eq!(text, format!("contents of {}", hair[0]).as_bytes());
}

/// A game that writes its name in each file.
struct Signed;

impl GameFiles for Signed {
    fn find(&self, path: &str) -> Option<String> {
        (path == "Sead/song.bytes").then(|| path.to_owned())
    }

    fn compare(&self, files: &[(&str, &Path)], _: Progress<'_>) -> Option<Vec<bool>> {
        Some(vec![false; files.len()])
    }

    fn encode(&self, path: &str, contents: Vec<u8>) -> Result<Vec<u8>, String> {
        if path.ends_with("wrong") {
            return Err("this is not the key of the game".into());
        }
        Ok([b"Melody ".to_vec(), contents].concat())
    }
}

#[test]
fn the_files_of_melody_of_memory_are_made_by_the_game() {
    let folder = folder(&["assetbundles/scenes/title", "Sead/song.bytes", "readme.txt"]);
    let output = folder.path().join("made.khmod");
    let make = |game| {
        let details = &details();
        create(folder.path(), MELODY, game, details, &output, &|_, _, _| {
            true
        })
    };
    assert!(matches!(make(None), Err(Error::NeedsGame)));
    let review = make(Some(&Signed)).unwrap();
    assert_eq!(
        review.part.files,
        ["Sead/song.bytes", "AssetBundles/scenes/title"]
    );
    assert_eq!(review.part.unknown, ["AssetBundles/scenes/title"]);

    let package = ModPackage::open(&output, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let manifest = package.manifest();
    let paths = changed_paths(manifest);
    assert_eq!(paths[0], format!("{MELODY_FILES}/Sead/song.bytes"));
    let action = manifest.variants[0].operations[0].action(&manifest.id);
    let mut written = Vec::new();
    package
        .copy_content_to(action.content_refs()[0], &mut written)
        .unwrap();
    assert_eq!(written, b"Melody contents of Sead/song.bytes");
    drop(package);

    fs::write(folder.path().join("Sead/wrong"), "text").unwrap();
    let error = make(Some(&Signed)).unwrap_err();
    assert_eq!(error.to_string(), "this is not the key of the game");
}

#[test]
fn the_videos_of_the_collections_can_be_in_any_folder() {
    const KH1: &str = "kh1-final-mix";
    let game = Installed(&["KH1Movie/OPN.mp4", "xa_ex_0010.mset"]);
    let folder = folder(&[
        "My mod/STEAM/dt/KH1Movie/OPN.mp4",
        "My mod/KH1Movie/readme.txt",
        "My mod/Files/xa_ex_0010.mset",
    ]);
    let found = look(&folder, KH1, Some(&game));
    assert_eq!(found.part.unknown, Vec::<String>::new());
    let output = folder.path().join("made.khmod");
    create(
        folder.path(),
        KH1,
        Some(&game),
        &details(),
        &output,
        &|_, _, _| true,
    )
    .unwrap();
    let package = ModPackage::open(output, &PackageLimits::default()).unwrap();
    assert_eq!(
        changed_paths(package.manifest()),
        ["xa_ex_0010.mset", "KH1Movie/OPN.mp4"]
    );
}
