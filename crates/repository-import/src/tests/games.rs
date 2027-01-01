//! The game of a mod and the collections for several games.

use moogle_domain::{AssetTarget, PatchAction};
use moogle_product_catalog::KH_GAMES;
use std::collections::BTreeSet;

use super::fixture::{Repository, open_package};
use crate::error::ImportError;
use crate::games::{
    map_game, recipe_name, resolve_game, resolve_manifest_game, select_collection_game,
    validate_collection_scope,
};
use crate::manifest;
use crate::manifest::LegacyManifest;

#[test]
fn maps_supported_legacy_game_ids_without_an_external_runtime() {
    assert_eq!(map_game("kh1").unwrap(), ("kh1-final-mix", "pc-hd-1.5-2.5"));
    assert_eq!(
        map_game("ddd").unwrap(),
        ("kh-dream-drop-distance-hd", "pc-hd-2.8")
    );
    assert!(map_game("unknown").is_err());
}

#[test]
fn game_selection_requires_evidence_or_an_explicit_choice() {
    assert_eq!(
        resolve_game(Some(" KH1 "), None).unwrap().0,
        "kh1-final-mix"
    );
    assert!(matches!(
        resolve_game(None, None),
        Err(ImportError::GameSelectionRequired)
    ));
    assert!(matches!(
        resolve_game(Some("unknown"), None),
        Err(ImportError::GameSelectionRequired)
    ));
    assert_eq!(
        resolve_game(None, Some("kh2-final-mix")).unwrap().0,
        "kh2-final-mix"
    );
    assert_eq!(
        resolve_game(Some("unknown"), Some("kh1-final-mix"))
            .unwrap()
            .0,
        "kh1-final-mix"
    );
    assert!(matches!(
        resolve_game(Some("kh1"), Some("kh2-final-mix")),
        Err(ImportError::GameMismatch { .. })
    ));
    assert!(resolve_game(None, Some("not-a-game")).is_err());
}

#[test]
fn missing_yaml_game_is_optional_but_cannot_be_imported_silently() {
    let yaml = b"title: Example\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: file.bin\n";
    let manifest: LegacyManifest = serde_yaml_ng::from_slice(yaml).unwrap();
    assert!(manifest.game.is_none());
    assert!(resolve_game(manifest.game.as_deref(), None).is_err());
}

#[test]
fn explicit_game_choices_produce_distinct_verified_packages() {
    let repository = Repository::new("title: Example\nassets:\n- name: remastered/a.bin\n  method: copy\n  source:\n  - name: file.bin\n")
        .file("file.bin", "synthetic payload");
    assert!(matches!(
        repository.import(None),
        Err(ImportError::GameSelectionRequired)
    ));
    let mut paths = BTreeSet::new();
    let mut identities = BTreeSet::new();
    for game in ["kh1-final-mix", "kh2-final-mix"] {
        let imported = repository.import(Some(game)).unwrap();
        assert!(paths.insert(imported.package_path.clone()));
        let package = open_package(&imported.package_path);
        assert_eq!(package.manifest().variants[0].games[0].as_str(), game);
        assert!(identities.insert(package.manifest().id.to_string()));
    }
}

#[test]
fn collection_scope_requires_a_declared_member_and_preserves_optional_assets() {
    let manifest = manifest::parse(
        b"title: Collection fixture\nisCollection: true\ncollectionGames: [kh1, kh2]\nassets:\n- name: global.bin\n  method: copy\n  source:\n  - name: global-source.bin\n- name: kh1.bin\n  method: copy\n  game: kh1\n  source:\n  - name: kh1-source.bin\n- name: kh2.bin\n  method: copy\n  game: kh2\n  source:\n  - name: kh2-source.bin\n- name: optional.bin\n  method: copy\n  game: kh1\n  collectionOptional: true\n  source:\n  - name: optional-source.bin\n",
    )
    .unwrap();
    assert_eq!(
        validate_collection_scope(&manifest).unwrap().unwrap(),
        ["kh1-final-mix", "kh2-final-mix"]
    );
    assert!(matches!(
        resolve_manifest_game(&manifest, None),
        Err(ImportError::GameSelectionRequired)
    ));
    assert!(matches!(
        resolve_manifest_game(&manifest, Some("bbs")),
        Err(ImportError::CollectionGameMismatch { .. })
    ));
    let selected = select_collection_game(manifest, "kh1-final-mix").unwrap();
    assert_eq!(
        selected.target_paths(),
        [
            "global.bin".to_owned(),
            "kh1.bin".to_owned(),
            "optional.bin".to_owned(),
        ]
    );
    let assets = selected.native_assets().unwrap();
    assert_eq!(assets.len(), 3);
    assert!(assets[0].optional.is_none());
    assert_eq!(
        assets[2].optional.as_ref().map(|it| it.id.as_str()),
        Some("collection-option-00003")
    );
}

#[test]
fn collection_imports_are_verified_game_specific_packages() {
    let repository = Repository::new("title: Collection fixture\nisCollection: true\ncollectionGames: [kh1, kh2]\nassets:\n- name: global.bin\n  method: copy\n  source:\n  - name: global-source.bin\n- name: kh1.bin\n  method: copy\n  game: kh1\n  source:\n  - name: kh1-source.bin\n- name: kh2.bin\n  method: copy\n  game: kh2\n  source:\n  - name: kh2-source.bin\n- name: optional.bin\n  method: copy\n  game: kh1\n  collectionOptional: true\n  source:\n  - name: optional-source.bin\n").file("global-source.bin", "global-source.bin").file("kh1-source.bin", "kh1-source.bin").file("kh2-source.bin", "kh2-source.bin").file("optional-source.bin", "optional-source.bin");
    let mut package_paths = BTreeSet::new();
    let mut package_ids = BTreeSet::new();
    for (selected, expected_specific, excluded_specific) in
        [("kh1", "kh1.bin", "kh2.bin"), ("kh2", "kh2.bin", "kh1.bin")]
    {
        let imported = repository.import(Some(selected)).unwrap();
        assert!(package_paths.insert(imported.package_path.clone()));
        let package = open_package(&imported.package_path);
        assert!(package_ids.insert(package.manifest().id.to_string()));
        let variant = &package.manifest().variants[0];
        let targets = variant
            .operations
            .iter()
            .map(|operation| match operation.target() {
                AssetTarget::Path(path) => path.as_str().to_owned(),
                other => panic!("unexpected collection target {other:?}"),
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(targets.len(), 2);
        assert!(targets.contains("global.bin"));
        assert!(targets.contains(expected_specific));
        assert!(!targets.contains(excluded_specific));
        assert!(!targets.contains("optional.bin"));
        if selected == "kh1" {
            assert_eq!(package.manifest().format_version, 3);
            assert_eq!(variant.optional_groups.len(), 1);
            let optional = &variant.optional_groups[0];
            assert_eq!(optional.id, "collection-option-00003");
            assert_eq!(optional.name, "optional.bin");
            assert_eq!(optional.operations.len(), 1);
            assert!(matches!(
                optional.operations[0].target(),
                AssetTarget::Path(path) if path.as_str() == "optional.bin"
            ));
        } else {
            assert!(variant.optional_groups.is_empty());
        }
    }
}

#[test]
fn a_collection_for_one_game_is_a_mod_of_that_game() {
    let recipe = |game: &str| {
        format!(
            "title: One\nisCollection: true\ncollectionGames: [{game}]\nassets:\n- name: a.bin\n  method: copy\n  game: {game}\n  source: [{{ name: a.bin }}]\n"
        )
    };
    let repository = Repository::new(&recipe("Recom")).file("a.bin", "a");
    let package = repository.package(None);
    let games = &package.manifest().variants[0].games;
    assert_eq!(games[0].as_str(), "kh-re-chain-of-memories");
    // The name of a game that nobody knows is still said.
    let manifest = manifest::parse(recipe("other").as_bytes()).unwrap();
    assert!(validate_collection_scope(&manifest).is_err());
}

#[test]
fn a_change_can_be_optional_without_a_collection() {
    let recipe = "title: One\ngame: kh1\nassets:\n- name: a.bin\n  method: copy\n  collectionOptional: true\n  source: [{ name: a.bin }]\n";
    let package = Repository::new(recipe).file("a.bin", "a").package(None);
    let variant = &package.manifest().variants[0];
    assert!(variant.operations.is_empty());
    assert_eq!(variant.optional_groups[0].name, "a.bin");
}

#[test]
fn collection_only_fields_are_rejected_without_collection_semantics() {
    for yaml in [
        "title: Invalid\ncollectionGames: [kh1]\nassets:\n- name: a.bin\n  method: copy\n  source: [{ name: source.bin }]\n",
        "title: Invalid\nassets:\n- name: a.bin\n  method: copy\n  game: kh1\n  source: [{ name: source.bin }]\n",
    ] {
        let manifest = manifest::parse(yaml.as_bytes()).unwrap();
        assert!(validate_collection_scope(&manifest).is_err());
    }
}

#[test]
fn a_new_recipe_says_a_game_that_can_be_read() {
    for game in KH_GAMES {
        let name = recipe_name(game.id);
        let found = name.map(|name| map_game(name).unwrap().0);
        assert_eq!(found, name.map(|_| game.id));
    }
    assert_eq!(recipe_name("kh-recoded"), None);
}

#[test]
fn the_unreal_games_add_the_paks_of_a_recipe() {
    let recipe = |file: &str| {
        let recipe = format!(
            "title: Voices\ngame: kh3\nassets:\n- name: {file}\n  method: copy\n  source:\n  - name: {file}\n"
        );
        Repository::new(&recipe).file(file, "a pak")
    };
    let package = recipe("Voices_P.PAK").package(None);
    let operation = &package.manifest().variants[0].operations[0];
    let PatchAction::Add(content) = operation.action(&package.manifest().id) else {
        panic!("a PAK is a new file");
    };
    let expected = format!("unreal-pak/{}.pak", content.digest.to_hex());
    assert!(matches!(operation.target(), AssetTarget::Path(path) if path.as_str() == expected));
    assert!(content.path.as_str().ends_with(".pak"));
    assert_eq!(package.manifest().format_version, 1);
    // These games do not read any other file.
    let result = recipe("voices.bin").import(None);
    assert!(matches!(result, Err(ImportError::NotForThisGame(file)) if file == "voices.bin"));
}
