//! The parts of a mod that the player can turn on.

use moogle_mod_package::OptionalOperationGroup;
use moogle_product_catalog::KH_GAMES;

use super::folders::{create_folder_in, files_of, imported, save};
use super::*;
use crate::{add_option, remove_option};

const FILES: [&str; 6] = [
    "obj/A.bin",
    "obj/b.bin",
    "options/Traje azul/obj/a.bin",
    "options/Traje azul/obj/c.bin",
    "options/Voces/obj/a.bin",
    "options/readme.txt",
];

fn options(manifest: &ModManifest) -> &[OptionalOperationGroup] {
    &manifest.variants[0].optional_groups
}

/// The options of each group.
fn groups(manifest: &ModManifest) -> Vec<(&str, Option<&str>)> {
    let options = options(manifest).iter();
    options
        .map(|option| (option.name.as_str(), option.only_one_of.as_deref()))
        .collect()
}

/// The files that each option changes.
fn paths(manifest: &ModManifest) -> Vec<(String, Vec<String>)> {
    let options = options(manifest).iter();
    let paths = |option: &OptionalOperationGroup| {
        let targets = option.operations.iter().map(|operation| operation.target());
        targets.map(|target| path_of(&target)).collect()
    };
    options
        .map(|option| (option.name.clone(), paths(option)))
        .collect()
}

#[test]
fn each_folder_of_options_is_one_of_them() {
    let folder = folder(&FILES);
    fs::create_dir(folder.path().join("options/Vacía")).unwrap();
    let found = look(&folder, KH2, None);
    assert_eq!(found.part.files, ["obj/A.bin", "obj/b.bin"]);
    assert_eq!(found.part.left_out, ["options/readme.txt"]);
    let names: Vec<_> = found.options.iter().map(|option| &option.name).collect();
    assert_eq!(names, ["Traje azul", "Vacía", "Voces"]);
    // The capital letters are the ones of the file that it replaces.
    assert_eq!(found.options[0].part.files, ["obj/A.bin", "obj/c.bin"]);
    assert!(found.options[1].part.files.is_empty());
    assert!(found.options[0].folder.is_dir());

    let (_, manifest) = made(&folder, KH2, &details());
    assert_eq!(manifest.format_version, 5);
    assert_eq!(changed_paths(&manifest), ["obj/A.bin", "obj/b.bin"]);
    assert_eq!(
        paths(&manifest),
        [
            (
                "Traje azul".to_owned(),
                vec!["obj/A.bin".to_owned(), "obj/c.bin".to_owned()]
            ),
            ("Voces".to_owned(), vec!["obj/A.bin".to_owned()]),
        ]
    );
    assert_eq!(options(&manifest)[0].id, "traje-azul");
}

#[test]
fn an_option_is_compared_with_the_game() {
    let folder = folder(&[
        "obj/p_ex100.mdlx",
        "options/Azul/obj/P_EX100.MDLX",
        "options/Azul/msg/us/sys.bar",
        "options/Azul/obj/new.mdlx",
        "options/Azul/notes.md",
    ]);
    fs::write(
        folder.path().join("options/Azul/msg/us/sys.bar"),
        "original",
    )
    .unwrap();
    let found = look(&folder, KH2, Some(&GAME));
    let option = &found.options[0].part;
    assert_eq!(option.files, ["obj/P_EX100.mdlx", "obj/new.mdlx"]);
    assert_eq!(option.unchanged, 1);
    assert_eq!(option.unknown, ["obj/new.mdlx"]);
    assert_eq!(option.left_out, ["notes.md"]);
}

#[test]
fn the_folder_and_the_package_have_the_same_options() {
    for game in KH_GAMES {
        let Ok(kind) = crate::game::find(game.id).map(|game| game.kind) else {
            continue;
        };
        let files: &[&str] = match kind {
            Kind::Unreal => &["a_P.pak", "options/Azul/a_P.pak", "options/Azul/b_P.pak"],
            Kind::Port => &[
                "fonts/a.bin",
                "hd/b.bin",
                "Sead/c.bin",
                "options/Azul/fonts/a.bin",
                "options/Azul/hd/b.bin",
                "options/Azul/Sead/c.bin",
            ],
            Kind::Collection => &[
                "obj/a.bin",
                "options/Azul/obj/a.bin",
                "options/Azul/scripts/a.lua",
            ],
        };
        let folder = folder(files);
        let place = tempfile::tempdir().unwrap();
        let saved = save(&folder, game.id, &details(), place.path());
        let (_, from_folder) = imported(&saved, place.path());
        let (_, from_package) = made(&folder, game.id, &details());
        // The ports have a folder for each mod, with the identifier in its name.
        let clean = |manifest| {
            let mut options = paths(manifest);
            for path in options.iter_mut().flat_map(|(_, paths)| paths) {
                if let Some((_, inside)) = path.split_once(")/") {
                    *path = inside.to_owned();
                }
            }
            options
        };
        assert_eq!(clean(&from_folder), clean(&from_package), "{}", game.id);
        assert_eq!(options(&from_folder).len(), 1, "{}", game.id);
    }
}

#[test]
fn the_folder_keeps_the_options_and_can_be_used_again() {
    let folder = folder(&FILES);
    let place = tempfile::tempdir().unwrap();
    let saved = save(&folder, KH2, &details(), place.path());
    let recipe = fs::read_to_string(saved.join("mod.yml")).unwrap();
    let expected = "\
preferences:
- title: Traje azul
  key: traje-azul
  type: options
  options:
  - Disabled
  - Enabled
  value: Disabled
- title: Voces
  key: voces
  type: options
  options:
  - Disabled
  - Enabled
  value: Disabled
assets:
- name: obj/A.bin
  method: copy
  game: kh2
  source:
  - name: obj/A.bin
- name: obj/b.bin
  method: copy
  game: kh2
  source:
  - name: obj/b.bin
- name: obj/A.bin
  method: copy
  game: kh2
  collectionOptional: true
  condition:
    key: traje-azul
    value: Enabled
  source:
  - name: options/Traje azul/obj/A.bin
";
    assert!(recipe.contains(expected), "{recipe}");
    let again = look_at(&saved, KH2);
    assert_eq!(again.part.files, ["obj/A.bin", "obj/b.bin"]);
    assert_eq!(again.part.left_out, ["mod.yml"]);
    assert_eq!(again.options.len(), 2);
    assert_eq!(files_of(&saved).len(), 6);
}

#[test]
fn a_mod_can_have_only_options() {
    let folder = folder(&["options/Azul/obj/a.bin"]);
    let (_, manifest) = made(&folder, KH2, &details());
    assert!(manifest.variants[0].operations.is_empty());
    assert_eq!(options(&manifest).len(), 1);
    let place = tempfile::tempdir().unwrap();
    let saved = save(&folder, KH2, &details(), place.path());
    let (_, manifest) = imported(&saved, place.path());
    assert!(manifest.variants[0].operations.is_empty());
}

#[test]
fn a_new_option_is_an_empty_folder() {
    let folder = folder(&["obj/a.bin"]);
    let added = add_option(folder.path(), " Voces: español ").unwrap();
    assert_eq!(added.name, "Voces- español");
    assert_eq!(added.folder, folder.path().join("options/Voces- español"));
    fs::write(added.folder.join("mine.bin"), "mine").unwrap();
    add_option(folder.path(), "Voces- español").unwrap();
    assert_eq!(fs::read(added.folder.join("mine.bin")).unwrap(), b"mine");
    let nameless = add_option(folder.path(), " ");
    assert!(matches!(nameless, Err(Error::OptionName(_))));
    let nowhere = add_option(&folder.path().join("other"), "Voces");
    assert!(matches!(nowhere, Err(Error::NoFolder)));
    // Its name would not fit in a profile.
    fs::create_dir(folder.path().join("options").join("long".repeat(20))).unwrap();
    let result = review(folder.path(), KH2, None, &|_, _, _| true);
    assert!(matches!(result, Err(Error::OptionName(_))));
}

#[test]
fn a_removed_option_keeps_its_files_in_another_place() {
    let folder = folder(&["obj/a.bin", "options/Azul/obj/a.bin", "options/Voces/.mine"]);
    let root = folder.path();
    let removed = root.join(".removed-options");
    fs::create_dir_all(root.join("options/Empty/obj")).unwrap();
    assert_eq!(remove_option(root, "Empty").unwrap(), None);
    assert!(!root.join("options/Empty").exists() && !removed.exists());

    let moved = remove_option(root, "Azul").unwrap();
    assert_eq!(moved, Some(removed.join("Azul")));
    assert!(removed.join("Azul/obj/a.bin").is_file());
    // A hidden file is also of the person.
    let moved = remove_option(root, "Voces").unwrap();
    assert!(moved.unwrap().join(".mine").is_file());

    let found = look(&folder, KH2, None);
    assert_eq!(found.part.files, ["obj/a.bin"]);
    assert!(found.options.is_empty() && found.part.left_out.is_empty());

    // Another one with the same name does not replace it.
    let again = add_option(root, "Azul").unwrap().folder;
    fs::write(again.join("b.bin"), "other").unwrap();
    let moved = remove_option(root, "Azul").unwrap();
    assert_eq!(moved, Some(removed.join("Azul (2)")));
}

#[test]
fn only_an_option_can_be_removed() {
    let folder = folder(&["obj/a.bin", "options/Azul/obj/a.bin", "options/notes.txt"]);
    for name in ["Rojo", "", ".", "..", "../obj", "Azul/obj", "notes.txt"] {
        assert_eq!(remove_option(folder.path(), name).unwrap(), None, "{name}");
    }
    assert_eq!(super::folders::files_of(folder.path()).len(), 3);
    let without_options = tempfile::tempdir().unwrap();
    assert_eq!(remove_option(without_options.path(), "a").unwrap(), None);
    let nowhere = remove_option(&folder.path().join("other"), "Azul");
    assert!(matches!(nowhere, Err(Error::NoFolder)));
}

#[test]
fn only_one_option_of_a_group_can_be_on() {
    let folder = folder(&[
        "obj/a.bin",
        "options/Azul/obj/a.bin",
        "options/Rojo/obj/a.bin",
        "options/Voces/voice/b.bin",
        "options/リク/obj/a.bin",
        "options/ソラ/obj/a.bin",
    ]);
    let group = |option: &str, group: &str| (option.to_owned(), group.to_owned());
    let details = ModDetails {
        // The capital letters of a group and the options that do not exist do not matter.
        groups: BTreeMap::from([
            group("Azul", " Color "),
            group("Rojo", "color"),
            group("Voces", " "),
            group("Otra", "Color"),
            group("リク", "Azul"),
            group("ソラ", "Azul"),
        ]),
        ..details()
    };
    let (_, manifest) = made(&folder, KH2, &details);
    assert_eq!(manifest.format_version, 6);
    let expected = [
        ("Azul", Some("Color")),
        ("Rojo", Some("Color")),
        ("Voces", None),
        ("ソラ", Some("Azul")),
        ("リク", Some("Azul")),
    ];
    assert_eq!(groups(&manifest), expected);

    let place = tempfile::tempdir().unwrap();
    let saved = save(&folder, KH2, &details, place.path());
    let recipe = fs::read_to_string(saved.join("mod.yml")).unwrap();
    let expected_recipe = "\
preferences:
- title: Color
  key: color
  type: options
  options:
  - Original
  - Azul
  - Rojo
  value: Original
- title: Voces
  key: voces
";
    assert!(recipe.contains(expected_recipe), "{recipe}");
    // The key of an option is not used again for a group with its name.
    assert!(
        recipe.contains("- title: Azul\n  key: azul-2\n"),
        "{recipe}"
    );
    let (_, manifest) = imported(&saved, place.path());
    let mut found = groups(&manifest);
    found.sort_unstable();
    assert_eq!(found, expected);

    // The next version starts with the same groups.
    let again = look_at(&saved, KH2);
    assert_eq!(again.groups["Rojo"], "Color");
    assert_eq!(again.groups.len(), 4);

    let long = ModDetails {
        groups: BTreeMap::from([group("Azul", &"long".repeat(20))]),
        ..details
    };
    let empty = tempfile::tempdir().unwrap();
    let result = create_folder_in(&folder, &long, empty.path());
    assert!(matches!(result, Err(Error::GroupName(_))));
}

#[test]
fn an_option_can_have_the_name_of_the_initial_one() {
    let folder = folder(&["options/Original/obj/a.bin", "options/Rojo/obj/a.bin"]);
    let group = |option: &str| (option.to_owned(), "Color".to_owned());
    let details = ModDetails {
        groups: BTreeMap::from([group("Original"), group("Rojo")]),
        ..details()
    };
    let place = tempfile::tempdir().unwrap();
    let saved = save(&folder, KH2, &details, place.path());
    let (_, manifest) = imported(&saved, place.path());
    assert!(manifest.variants[0].operations.is_empty());
    assert_eq!(options(&manifest).len(), 2);
}

/// Other programs use all the options at once, except in a collection.
#[test]
fn the_options_are_also_off_in_other_programs() {
    let folder = folder(&FILES);
    let recipe_of = |folder: &TempDir, game: &str| {
        let place = tempfile::tempdir().unwrap();
        let saved = save(folder, game, &details(), place.path());
        let (_, manifest) = imported(&saved, place.path());
        assert_eq!(manifest.variants[0].games[0].as_str(), game);
        fs::read_to_string(saved.join("mod.yml")).unwrap()
    };
    let recipe = recipe_of(&folder, KH2);
    assert!(recipe.contains("\nisCollection: true\ncollectionGames:\n- kh2\n"));
    assert!(!recipe.contains("\ngame: "), "{recipe}");
    assert_eq!(
        recipe.matches("collectionOptional: true").count(),
        recipe.matches("condition:").count()
    );
    // A mod without options, and the games that those programs do not have, stay as they were.
    let simple = super::folder(&["obj/a.bin"]);
    assert!(recipe_of(&simple, KH2).contains("\ngame: kh2\n"));
    let paks = super::folder(&["a_P.pak", "options/Blue/b_P.pak"]);
    assert!(recipe_of(&paks, KH3).contains("\ngame: kh3\n"));
}
