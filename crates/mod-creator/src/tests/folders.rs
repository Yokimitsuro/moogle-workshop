//! The mods that are saved as a folder with a `mod.yml`.

use moogle_product_catalog::KH_GAMES;
use moogle_repository_import::inspect_legacy_archive_with_progress;
use std::fs::File;
use std::io::Write;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::create_folder;

pub(super) fn save(
    folder: &TempDir,
    game: &str,
    details: &ModDetails,
    destination: &Path,
) -> PathBuf {
    let result = create_folder(
        folder.path(),
        game,
        needed_for(game),
        details,
        destination,
        &|_, _, _| true,
    );
    result.unwrap().1.path
}

pub(super) fn create_folder_in(
    folder: &TempDir,
    details: &ModDetails,
    destination: &Path,
) -> Result<(), Error> {
    let go_on: Progress<'_> = &|_, _, _| true;
    create_folder(folder.path(), KH2, None, details, destination, go_on).map(|_| ())
}

pub(super) fn files_of(folder: &Path) -> Vec<String> {
    let files = crate::folder::list(folder, &|_, _, _| true).unwrap();
    files.into_iter().map(|file| file.path).collect()
}

/// Compresses the folder and imports it, as a player does with a mod that was downloaded.
pub(super) fn imported(folder: &Path, place: &Path) -> (ModPackage, ModManifest) {
    let zip = place.join("mod.zip");
    let mut archive = ZipWriter::new(File::create(&zip).unwrap());
    let name = folder.file_name().unwrap().to_str().unwrap();
    for file in files_of(folder) {
        let options = SimpleFileOptions::default();
        archive
            .start_file(format!("{name}/{file}"), options)
            .unwrap();
        archive
            .write_all(&fs::read(folder.join(file)).unwrap())
            .unwrap();
    }
    archive.finish().unwrap();
    let mod_of_the_zip = inspect_legacy_archive_with_progress(&zip, place, &|_, _, _| {}).unwrap();
    let review = mod_of_the_zip.review();
    assert!(review.can_import, "{:?}", review.warnings);
    let made = mod_of_the_zip.finish(place, None).unwrap();
    let package = ModPackage::open(made.package_path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let manifest = package.manifest().clone();
    (package, manifest)
}

#[test]
fn a_folder_changes_the_same_files_as_a_package() {
    for game in KH_GAMES {
        let Ok(kind) = crate::game::find(game.id).map(|game| game.kind) else {
            continue;
        };
        let files: &[&str] = match kind {
            Kind::Unreal => &["a_P.pak", "extra/B_P.PAK"],
            Kind::Port => &["fonts/a.bin", "hd/b.bin", "graphics/c.bin", "Sead/d.bin"],
            Kind::Collection => &["obj/a.bin", "remastered/obj/a.bin/-0.dds", "scripts/a.lua"],
        };
        let folder = folder(files);
        let place = tempfile::tempdir().unwrap();
        let saved = save(&folder, game.id, &details(), place.path());
        let (_, from_folder) = imported(&saved, place.path());
        let (_, from_package) = made(&folder, game.id, &details());
        // The ports have a folder for each mod, with the identifier in its name.
        let paths = |manifest| {
            let paths = changed_paths(manifest).into_iter();
            let inside = |path: String| match path.split_once(")/") {
                Some((_, inside)) => inside.to_owned(),
                None => path,
            };
            paths.map(inside).collect::<Vec<_>>()
        };
        assert_eq!(paths(&from_folder), paths(&from_package), "{}", game.id);
        assert!(!from_folder.variants[0].operations.is_empty());
        assert_eq!(
            from_folder.variants[0].games,
            from_package.variants[0].games
        );
        assert_eq!(
            from_folder.variants[0].editions,
            from_package.variants[0].editions
        );
    }
}

#[test]
fn the_folder_is_like_a_repository() {
    let folder = folder(&["OBJ/a.bin", "readme.txt"]);
    let icon = folder.path().join("picture.png");
    fs::write(&icon, png()).unwrap();
    let details = ModDetails {
        name: "121: My mod".into(),
        version: "it is not used".into(),
        icon: Some(icon),
        ..details()
    };
    let place = tempfile::tempdir().unwrap();
    let saved = save(&folder, KH2, &details, place.path());
    assert_eq!(saved, place.path().join("121- My mod"));
    assert_eq!(files_of(&saved), ["OBJ/a.bin", "icon.png", "mod.yml"]);
    let recipe = fs::read_to_string(saved.join("mod.yml")).unwrap();
    let expected = "title: '121: My mod'\noriginalAuthor: Ana\ndescription: |-\n  Two\n  lines\n\
        game: kh2\nlogo: icon.png\nassets:\n- name: OBJ/a.bin\n  method: copy\n  source:\n  \
        - name: OBJ/a.bin\n";
    assert_eq!(recipe, expected);
    let (package, manifest) = imported(&saved, place.path());
    assert_eq!(manifest.name, "121: My mod");
    assert_eq!(manifest.authors, ["Ana"]);
    let icon = package.presentation(false).unwrap().icon.unwrap();
    assert_eq!(icon.bytes, png());
    // The author can go on from this folder.
    let found = review(&saved, KH2, None, &|_, _, _| true).unwrap();
    assert_eq!(found.name, "121: My mod");
    assert_eq!(found.author.as_deref(), Some("Ana"));
    assert_eq!(found.part.files, ["OBJ/a.bin"]);
    assert_eq!(found.part.left_out, ["mod.yml"]);
}

#[test]
fn no_other_folder_is_changed() {
    let folder = folder(&["obj/a.bin"]);
    let place = tempfile::tempdir().unwrap();
    let mine = place.path().join("My mod");
    fs::create_dir(&mine).unwrap();
    fs::write(mine.join("mod.yml"), "mine").unwrap();
    let result = create_folder_in(&folder, &details(), place.path());
    assert!(matches!(result, Err(Error::FolderExists)));
    assert_eq!(fs::read(mine.join("mod.yml")).unwrap(), b"mine");
    let result = create_folder_in(&folder, &details(), &folder.path().join("obj"));
    assert!(matches!(result, Err(Error::InsideFiles)));
    assert_eq!(files_of(folder.path()), ["obj/a.bin"]);
}

#[test]
fn a_cancelled_folder_leaves_nothing() {
    let folder = folder(&["obj/a.bin"]);
    let place = tempfile::tempdir().unwrap();
    let stop = |stage: &str, _, _| stage != "packing";
    let result = create_folder(folder.path(), KH2, None, &details(), place.path(), &stop);
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(fs::read_dir(place.path()).unwrap().count(), 0);
}

#[test]
fn a_mod_says_which_other_mods_it_needs() {
    let folder = folder(&["obj/a.bin"]);
    let details = |needs: &[&str]| ModDetails {
        needs: needs.iter().map(ToString::to_string).collect(),
        ..details()
    };
    let needed = details(&[
        "https://github.com/Aqua/Big-Mod.git",
        " aqua/big-mod ",
        "Ventus/other",
    ]);
    let (_, manifest) = made(&folder, KH2, &needed);
    assert_eq!(manifest.format_version, 6);
    let found: Vec<_> = manifest
        .dependencies
        .iter()
        .map(|it| (it.id.as_str(), it.url.as_deref().unwrap()))
        .collect();
    let expected = [
        (
            "external.github.com.aqua.big-mod.kh2-final-mix",
            "https://github.com/Aqua/Big-Mod",
        ),
        (
            "external.github.com.ventus.other.kh2-final-mix",
            "https://github.com/Ventus/other",
        ),
    ];
    assert_eq!(found, expected);

    let place = tempfile::tempdir().unwrap();
    let saved = save(&folder, KH2, &needed, place.path());
    let recipe = fs::read_to_string(saved.join("mod.yml")).unwrap();
    let list = "game: kh2\ndependencies:\n- name: Aqua/Big-Mod\n- name: Ventus/other\nassets:";
    assert!(recipe.contains(list), "{recipe}");
    let (_, imported) = imported(&saved, place.path());
    let ids = imported.dependencies.iter().map(|it| it.id.as_str());
    assert!(ids.eq(expected.map(|(id, _)| id)));
    let again = look_at(&saved, KH2);
    assert_eq!(again.needs, ["aqua/big-mod", "ventus/other"]);

    let place = tempfile::tempdir().unwrap();
    for wrong in ["", "aqua", "https://example.com/a/b", "a/b/c"] {
        let result = create_folder_in(&folder, &details(&[wrong]), place.path());
        assert!(matches!(result, Err(Error::NeededMod(_))), "{wrong}");
    }
}
