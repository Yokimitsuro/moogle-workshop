use super::actions::*;
use super::tables::*;
use super::*;
use crate::error::ImportError;
use crate::limits::MAX_MANIFEST_BYTES;

#[test]
fn accepts_a_manifest_larger_than_the_old_one_mibibyte_limit() {
    let mut yaml = String::from("# ");
    yaml.push_str(&"x".repeat(2 * 1024 * 1024));
    yaml.push_str(
        "\ntitle: Synthetic\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n",
    );
    assert!(yaml.len() > 1024 * 1024);
    assert!(parse(yaml.as_bytes()).is_ok());
}

#[test]
fn rejects_a_manifest_above_the_bounded_parser_limit() {
    let bytes = vec![b'#'; MAX_MANIFEST_BYTES as usize + 1];
    assert!(matches!(parse(&bytes), Err(ImportError::ManifestTooLarge)));
}

#[test]
fn index_only_localset_entry_is_preserved_as_a_native_recipe() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: table.bin\n  method: binarc\n  source:\n  - index: 4\n    type: list\n    method: listpatch\n    source:\n    - name: data/table.yml\n      type: localset\n").unwrap();
    assert_eq!(manifest.assets[0].source[0].index, Some(4));
    assert!(manifest.unsupported_methods().is_empty());
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &tree.entries[0],
        ArchiveTreeEntry {
            selector: NativeSelector::Position(4),
            action: NativeAction::ListPatch {
                kind: NativeListPatchKind::LocalSet,
                sources
            }
        } if *sources == ["data/table.yml"]
    ));
}

#[test]
fn expands_multi_and_normalizes_windows_paths_without_dropping_destinations() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: msg\\us\\a.bin\n  method: copy\n  multi:\n  - name: msg/fr/a.bin\n  - name: msg/us/a.bin\n  source:\n  - name: files\\data.bin\n").unwrap();
    let copies = manifest.native_assets().unwrap();
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[0].target, "msg/us/a.bin");
    assert_eq!(copies[1].target, "msg/fr/a.bin");
    assert!(matches!(
        &copies[1].action,
        NativeAction::Copy(source) if source == "files/data.bin"
    ));
}

#[test]
fn accepts_required_targets_and_safe_legacy_highdef_paths() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: remastered/example.bin\n  method: copy\n  required: true\n  source:\n  - name: files/data.bin\n    highdef: files/data-hd.bin\n").unwrap();
    assert_eq!(
        manifest.assets[0].source[0].highdef.as_deref(),
        Some("files/data-hd.bin")
    );
    let assets = manifest.native_assets().unwrap();
    assert!(assets[0].target_is_optional);
}

#[test]
fn normalizes_declared_logo_and_rejects_unsafe_logo_paths() {
    let manifest = parse(b"title: Synthetic\nlogo: artwork\\custom.brand\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n").unwrap();
    assert_eq!(manifest.logo.as_deref(), Some("artwork/custom.brand"));

    for logo in ["../icon.png", "/icon.png", "C:\\icon.png"] {
        let yaml = format!(
            "title: Synthetic\nlogo: '{logo}'\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n"
        );
        assert!(parse(yaml.as_bytes()).is_err(), "accepted {logo}");
    }
}

#[test]
fn accepts_known_specifications_and_rejects_future_versions() {
    for version in [0, 1] {
        let yaml = format!(
            "title: Synthetic\nspecifications: {version}\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n"
        );
        assert_eq!(
            parse(yaml.as_bytes()).unwrap().specifications,
            Some(version)
        );
    }
    assert!(
        parse(b"title: Synthetic\nspecifications: 2\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n").is_err()
    );
}

#[test]
fn accepts_motion_set_metadata_only_on_bar_recipes() {
    for (value, expected) in [
        ("Player", LegacyMotionsetType::Player),
        ("raw", LegacyMotionsetType::Raw),
        ("0", LegacyMotionsetType::Default),
    ] {
        let yaml = format!(
            "title: Synthetic\nassets:\n- name: object.bar\n  method: binarc\n  motionsetType: {value}\n  source:\n  - name: data\n    type: Binary\n    method: copy\n    source:\n    - name: source.bin\n"
        );
        let manifest = parse(yaml.as_bytes()).unwrap();
        assert_eq!(manifest.assets[0].motionset_type, Some(expected));
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected BAR recipe");
        };
        assert_eq!(tree.motionset_type, Some(expected));
    }

    let nested = parse(
        b"title: Synthetic\nassets:\n- name: outer.bar\n  method: binarc\n  source:\n  - name: nest\n    type: Binary\n    method: binarc\n    motionsetType: Raw\n    source:\n    - name: data\n      type: Binary\n      method: copy\n      source:\n      - name: source.bin\n",
    )
    .unwrap()
    .native_assets()
    .unwrap();
    let NativeAction::Archive(outer) = &nested[0].action else {
        panic!("expected outer BAR recipe");
    };
    let NativeAction::Archive(inner) = &outer.entries[0].action else {
        panic!("expected nested BAR recipe");
    };
    assert_eq!(inner.motionset_type, Some(LegacyMotionsetType::Raw));

    for declaration in [
        "- name: example.bin\n  method: copy\n  motionsetType: Player\n  source:\n  - name: source.bin\n",
        "- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n    motionsetType: Player\n",
        "- name: object.bar\n  method: binarc\n  motionsetType: 3\n  source:\n  - name: data\n    type: Binary\n    method: copy\n    source:\n    - name: source.bin\n",
    ] {
        let yaml = format!("title: Synthetic\nassets:\n{declaration}");
        assert!(parse(yaml.as_bytes()).is_err(), "accepted {declaration}");
    }
}

#[test]
fn parses_collection_scope_as_typed_metadata() {
    let manifest = parse(b"title: Synthetic\nisCollection: true\ncollectionGames: [kh1, kh2]\nassets:\n- name: scripts/test.lua\n  method: copy\n  game: kh1\n  collectionOptional: true\n  source:\n  - name: files/test.lua\n").unwrap();
    assert!(manifest.is_collection);
    assert_eq!(manifest.collection_games, ["kh1", "kh2"]);
    assert_eq!(manifest.assets[0].game.as_deref(), Some("kh1"));
    assert!(manifest.assets[0].collection_optional);
    assert!(manifest.assets[0].extra.is_empty());
}

#[test]
fn rejects_unsafe_legacy_highdef_paths() {
    assert!(parse(b"title: Synthetic\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: files/data.bin\n    highdef: ../outside.bin\n").is_err());
}

#[test]
fn refuses_missing_leaf_paths_and_traversal_in_every_position() {
    for source in [
        "index: 4",
        "name: ..\\secret",
        "name: /absolute",
        "name: C:\\secret",
    ] {
        let yaml = format!(
            "title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n  source:\n  - {source}\n"
        );
        assert!(parse(yaml.as_bytes()).is_err(), "{source}");
    }
    assert!(parse(b"title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n  multi:\n  - name: ..\\outside.bin\n  source:\n  - name: safe.bin\n").is_err());
}

#[test]
fn never_treats_nested_copy_as_a_file_or_ignores_unsupported_options() {
    let yaml = "title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n  unknownBehavior: true\n  source:\n  - name: source.bin\n";
    assert!(parse(yaml.as_bytes()).unwrap().native_assets().is_err());
    let manifest = parse(b"title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n  source:\n  - name: sub\n    method: copy\n    source:\n    - name: input.bin\n").unwrap();
    assert!(manifest.native_assets().is_err());
}

#[test]
fn selects_only_pc_assets_and_normalizes_the_public_platform_values() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: default.bin\n  method: copy\n  source:\n  - name: default-source.bin\n- name: both.bin\n  method: copy\n  platform: both\n  source:\n  - name: both-source.bin\n- name: empty.bin\n  method: copy\n  platform: \"\"\n  source:\n  - name: empty-source.bin\n- name: pc.bin\n  method: copy\n  platform: PC\n  source:\n  - name: pc-source.bin\n- name: ignored.bin\n  method: future-ps2-recipe\n  platform: ps2\n  source:\n  - name: absent-source.bin\n",
    )
    .unwrap();
    assert_eq!(
        manifest.target_paths(),
        ["default.bin", "both.bin", "empty.bin", "pc.bin"]
    );
    assert!(manifest.unsupported_methods().is_empty());
    assert!(manifest.copy_blockers().is_empty());
    assert_eq!(manifest.native_assets().unwrap().len(), 4);

    let ps2_only = parse(
        b"title: Synthetic\nassets:\n- name: ignored.bin\n  method: copy\n  platform: ps2\n  source:\n  - name: ignored-source.bin\n",
    )
    .unwrap();
    assert!(matches!(
        ps2_only.native_assets(),
        Err(ImportError::Manifest(message))
            if message == "This mod.yml does not contain any assets for PC."
    ));

    assert!(parse(
        b"title: Synthetic\nassets:\n- name: invalid.bin\n  method: copy\n  platform: console\n  source:\n  - name: source.bin\n"
    )
    .is_err());
}

#[test]
fn preserves_valid_package_routing_and_rejects_unsafe_identifiers() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: data.bin\n  package: KH2_FIFTH\n  method: copy\n  source:\n  - name: source.bin\n").unwrap();
    let assets = manifest.native_assets().unwrap();
    assert_eq!(assets[0].package.as_deref(), Some("kh2_fifth"));

    for package in ["", "../kh2_fifth", "kh2/fifth", "kh2 fifth"] {
        let yaml = format!(
            "title: Synthetic\nassets:\n- name: data.bin\n  package: '{package}'\n  method: copy\n  source:\n  - name: source.bin\n"
        );
        assert!(parse(yaml.as_bytes()).is_err(), "{package}");
    }
}

#[test]
fn bounds_yaml_tree_depth() {
    let yaml = format!(
        "title: Synthetic\nassets: {}0{}",
        "[".repeat(34),
        "]".repeat(34)
    );
    assert!(parse(yaml.as_bytes()).is_err());
}

#[test]
fn translates_indexed_archive_copy_to_a_native_tree() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - index: 2\n    method: copy\n    source:\n    - name: files/replacement.bin\n").unwrap();
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(tree.entries[0].selector, NativeSelector::Position(2));
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::Copy(path) if path == "files/replacement.bin"
    ));
}

#[test]
fn translates_an_omitted_archive_selector_to_position_zero() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - method: copy\n    source:\n    - name: files/replacement.bin\n").unwrap();
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(tree.entries[0].selector, NativeSelector::Position(0));
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::Copy(path) if path == "files/replacement.bin"
    ));
}

#[test]
fn archive_translation_maps_documented_symbolic_types() {
    let symbolic = parse(b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: item\n    type: list\n    method: copy\n    source:\n    - name: files/replacement.bin\n").unwrap();
    let assets = symbolic.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        tree.entries[0].selector,
        NativeSelector::Named {
            kind: 2,
            name: "item".into()
        }
    );
}

#[test]
fn names_that_look_like_numbers_stay_as_text() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: ard/dc05.ard\n  method: binarc\n  source:\n  - name: 0121\n    type: areadataspawn\n    method: copy\n    source:\n    - name: a.bin\n").unwrap();
    assert_eq!(manifest.assets[0].source[0].name, "0121");
}

#[test]
fn long_archive_names_are_cut_like_in_the_file() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: ard/dc05.ard\n  method: binarc\n  source:\n  - name: starting_abilities\n    type: areadataspawn\n    method: copy\n    source:\n    - name: a.bin\n").unwrap();
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    let NativeSelector::Named { name, .. } = &tree.entries[0].selector else {
        panic!("expected a name");
    };
    assert_eq!(name, "star");
}

#[test]
fn repeated_changes_are_joined_in_order() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: ard/a.ard\n  method: binarc\n  source:\n  - name: btl\n    type: areadatascript\n    method: areadatascript\n    source: [{ name: one.script }]\n  - name: btl\n    type: areadatascript\n    method: areadatascript\n    source: [{ name: two.script }]\n- name: obj/a.mset\n  method: copy\n  source: [{ name: first.mset }]\n- name: ard/a.ard\n  method: binarc\n  source:\n  - name: btl\n    type: areadatascript\n    method: areadatascript\n    source: [{ name: three.script }]\n  - name: evt\n    type: areadatascript\n    method: areadatascript\n    source: [{ name: evt.script }]\n- name: obj/a.mset\n  method: copy\n  source: [{ name: second.mset }]\n").unwrap();
    let assets = manifest.native_assets().unwrap();
    assert_eq!(assets.len(), 2);
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(tree.entries.len(), 2);
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::AreaDataScript { sources }
            if *sources == ["one.script", "two.script", "three.script"]
    ));
    assert!(matches!(
        &assets[1].action,
        NativeAction::Copy(path) if path == "second.mset"
    ));

    // The archive of the mod is changed, and not the one of the game.
    let mixed = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: copy\n  source: [{ name: a.bin }]\n- name: 03system.bin\n  method: binarc\n  source: [{ name: item, type: list, method: copy, source: [{ name: b.bin }] }]\n").unwrap();
    assert!(matches!(
        &mixed.native_assets().unwrap()[0].action,
        NativeAction::ChangedCopy { source, changes }
            if source == "a.bin" && changes.entries.len() == 1
    ));
}

#[test]
fn archive_translation_maps_documented_opaque_types() {
    for (symbolic, expected) in [
        ("Dummy", 0),
        ("Binary", 1),
        ("List", 2),
        ("Bdx", 3),
        ("Model", 4),
        ("DrawOctalTree", 5),
        ("CollisionOctalTree", 6),
        ("ModelTexture", 7),
        ("Dpx", 8),
        ("Motion", 9),
        ("Tim2", 10),
        ("CameraOctalTree", 11),
        ("AreaDataSpawn", 12),
        ("AreaDataScript", 13),
        ("FogColor", 14),
        ("ColorOctalTree", 15),
        ("MotionTriggers", 16),
        ("Anb", 17),
        ("Pax", 18),
        ("MapCollision2", 19),
        ("Motionset", 20),
        ("BgObjPlacement", 21),
        ("Event", 22),
        ("ModelCollision", 23),
        ("imgd", 24),
        ("seqd", 25),
        ("Layout", 28),
        ("imgz", 29),
        ("AnimationMap", 30),
        ("Seb", 31),
        ("Wd", 32),
        ("Unknown33", 33),
        ("IopVoice", 34),
        ("RawBitmap", 36),
        ("MemoryCard", 37),
        ("WrappedCollisionData", 38),
        ("Unknown39", 39),
        ("Unknown40", 40),
        ("Unknown41", 41),
        ("Minigame", 42),
        ("JimiData", 43),
        ("Progress", 44),
        ("Synthesis", 45),
        ("BarUnknown", 46),
        ("Vibration", 47),
        ("Vag", 48),
    ] {
        let yaml = format!(
            "title: Synthetic\nassets:\n- name: data/example.bar\n  method: binarc\n  source:\n  - name: test\n    type: {symbolic}\n    method: copy\n    source:\n    - name: files/replacement.bin\n"
        );
        let assets = parse(yaml.as_bytes()).unwrap().native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            tree.entries[0].selector,
            NativeSelector::Named {
                kind: expected,
                name: "test".into()
            }
        );
    }
}

#[test]
fn copy_leaf_accepts_inert_legacy_type_metadata() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: system.bin\n  method: binarc\n  source:\n  - name: memt\n    type: List\n    method: copy\n    source:\n    - name: data/MEMT\n      type: memt\n",
    )
    .unwrap();
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::Copy(source) if source == "data/MEMT"
    ));
}

#[test]
fn translates_supported_list_patches_and_rejects_other_table_types() {
    let supported = parse(b"title: Synthetic\nassets:\n- name: system.bin\n  method: binarc\n  source:\n  - name: trsr\n    type: List\n    method: listpatch\n    source:\n    - name: data/treasures.yml\n      type: trsr\n").unwrap();
    let assets = supported.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Treasure,
            sources
        } if *sources == ["data/treasures.yml"]
    ));

    let localset = parse(b"title: Synthetic\nassets:\n- name: 07localset.bin\n  method: binarc\n  source:\n  - index: 4\n    type: List\n    method: listpatch\n    source:\n    - name: data/localset.yml\n      type: localset\n").unwrap();
    let localset_assets = localset.native_assets().unwrap();
    let NativeAction::Archive(localset_tree) = &localset_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &localset_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::LocalSet,
            sources
        } if *sources == ["data/localset.yml"]
    ));

    let skeleton = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: sklt\n    type: List\n    method: listpatch\n    source:\n    - name: data/skeleton.yml\n      type: sklt\n").unwrap();
    let skeleton_assets = skeleton.native_assets().unwrap();
    let NativeAction::Archive(skeleton_tree) = &skeleton_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &skeleton_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Skeleton,
            sources
        } if *sources == ["data/skeleton.yml"]
    ));

    let went = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: went\n    type: List\n    method: listpatch\n    source:\n    - name: data/went.yml\n      type: went\n").unwrap();
    let went_assets = went.native_assets().unwrap();
    let NativeAction::Archive(went_tree) = &went_assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        went_tree.entries[0].selector,
        NativeSelector::Named {
            kind: 2,
            name: "went".into()
        }
    );
    assert!(matches!(
        &went_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Went,
            sources
        } if *sources == ["data/went.yml"]
    ));

    let member = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: memt\n    type: List\n    method: listpatch\n    source:\n    - name: data/member.yml\n      type: memt\n").unwrap();
    let member_assets = member.native_assets().unwrap();
    let NativeAction::Archive(member_tree) = &member_assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        member_tree.entries[0].selector,
        NativeSelector::Named {
            kind: 2,
            name: "memt".into()
        }
    );
    assert!(matches!(
        &member_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Member,
            sources
        } if *sources == ["data/member.yml"]
    ));

    let area_info = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: arif\n    type: List\n    method: listpatch\n    source:\n    - name: data/arif.yml\n      type: arif\n").unwrap();
    let area_info_assets = area_info.native_assets().unwrap();
    let NativeAction::Archive(area_info_tree) = &area_info_assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        area_info_tree.entries[0].selector,
        NativeSelector::Named {
            kind: 2,
            name: "arif".into()
        }
    );
    assert!(matches!(
        &area_info_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::AreaInfo,
            sources
        } if *sources == ["data/arif.yml"]
    ));

    let item = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: item\n    type: List\n    method: listpatch\n    source:\n    - name: data/items.yml\n      type: item\n").unwrap();
    let item_assets = item.native_assets().unwrap();
    let NativeAction::Archive(item_tree) = &item_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &item_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Item,
            sources
        } if *sources == ["data/items.yml"]
    ));

    let libretto = parse(b"title: Synthetic\nassets:\n- name: libretto-hb.bar\n  method: binarc\n  source:\n  - name: hb\n    type: List\n    method: listpatch\n    source:\n    - name: data/libretto.yml\n      type: libretto\n").unwrap();
    let libretto_assets = libretto.native_assets().unwrap();
    let NativeAction::Archive(libretto_tree) = &libretto_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &libretto_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Libretto,
            sources
        } if *sources == ["data/libretto.yml"]
    ));

    let unsupported = parse(b"title: Synthetic\nassets:\n- name: system.bin\n  method: binarc\n  source:\n  - name: othr\n    type: List\n    method: listpatch\n    source:\n    - name: data/other.yml\n      type: unknown_table\n").unwrap();
    assert!(matches!(
        unsupported.native_assets(),
        Err(ImportError::UnsupportedMethod(method)) if method == "listpatch/unknown_table"
    ));

    let prize = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: przt\n    type: List\n    method: listpatch\n    source:\n    - name: data/prizes.yml\n      type: przt\n").unwrap();
    let prize_assets = prize.native_assets().unwrap();
    let NativeAction::Archive(prize_tree) = &prize_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &prize_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Prize,
            sources
        } if *sources == ["data/prizes.yml"]
    ));

    let battle_level = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: btlv\n    type: List\n    method: listpatch\n    source:\n    - name: data/battle-levels.yml\n      type: btlv\n").unwrap();
    let battle_level_assets = battle_level.native_assets().unwrap();
    let NativeAction::Archive(battle_level_tree) = &battle_level_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &battle_level_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::BattleLevel,
            sources
        } if *sources == ["data/battle-levels.yml"]
    ));

    let magic = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: magc\n    type: List\n    method: listpatch\n    source:\n    - name: data/magic.yml\n      type: magc\n").unwrap();
    let magic_assets = magic.native_assets().unwrap();
    let NativeAction::Archive(magic_tree) = &magic_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &magic_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Magic,
            sources
        } if *sources == ["data/magic.yml"]
    ));

    let limit = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: limt\n    type: List\n    method: listpatch\n    source:\n    - name: data/limits.yml\n      type: limt\n").unwrap();
    let limit_assets = limit.native_assets().unwrap();
    let NativeAction::Archive(limit_tree) = &limit_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &limit_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Limit,
            sources
        } if *sources == ["data/limits.yml"]
    ));

    let voice = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: vtbl\n    type: List\n    method: listpatch\n    source:\n    - name: data/voices.yml\n      type: vtbl\n").unwrap();
    let voice_assets = voice.native_assets().unwrap();
    let NativeAction::Archive(voice_tree) = &voice_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &voice_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::Voice,
            sources
        } if *sources == ["data/voices.yml"]
    ));

    let enemy = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: enmp\n    type: List\n    method: listpatch\n    source:\n    - name: data/enemies.yml\n      type: enmp\n").unwrap();
    let enemy_assets = enemy.native_assets().unwrap();
    let NativeAction::Archive(enemy_tree) = &enemy_assets[0].action else {
        panic!("expected archive tree");
    };
    assert!(matches!(
        &enemy_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::EnemyParams,
            sources
        } if *sources == ["data/enemies.yml"]
    ));

    let attack = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: atkp\n    type: List\n    method: listpatch\n    source:\n    - name: data/attacks.yml\n      type: atkp\n").unwrap();
    let attack_assets = attack.native_assets().unwrap();
    let NativeAction::Archive(attack_tree) = &attack_assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        attack_tree.entries[0].selector,
        NativeSelector::Named {
            kind: 2,
            name: "atkp".into()
        }
    );
    assert!(matches!(
        &attack_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::AttackParams,
            sources
        } if *sources == ["data/attacks.yml"]
    ));

    let sound_info = parse(b"title: Synthetic\nassets:\n- name: 12soundinfo.bar\n  method: binarc\n  source:\n  - name: zz\n    type: List\n    method: listpatch\n    source:\n    - name: data/sound.yml\n      type: soundinfo\n").unwrap();
    let sound_assets = sound_info.native_assets().unwrap();
    let NativeAction::Archive(sound_tree) = &sound_assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        sound_tree.entries[0].selector,
        NativeSelector::Named {
            kind: 2,
            name: "zz".into()
        }
    );
    assert!(matches!(
        &sound_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::SoundInfo,
            sources
        } if *sources == ["data/sound.yml"]
    ));

    let system = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: pref\n    type: Binary\n    method: binarc\n    source:\n    - name: sstm\n      type: List\n      method: listpatch\n      source:\n      - name: data/system.yml\n        type: sstm\n").unwrap();
    let system_assets = system.native_assets().unwrap();
    let NativeAction::Archive(system_tree) = &system_assets[0].action else {
        panic!("expected outer archive tree");
    };
    assert_eq!(
        system_tree.entries[0].selector,
        NativeSelector::Named {
            kind: 1,
            name: "pref".into()
        }
    );
    let NativeAction::Archive(preference_tree) = &system_tree.entries[0].action else {
        panic!("expected preference archive tree");
    };
    assert!(matches!(
        &preference_tree.entries[0].action,
        NativeAction::ListPatch {
            kind: NativeListPatchKind::SystemParams,
            sources
        } if *sources == ["data/system.yml"]
    ));
}

#[test]
fn rejects_nested_only_tables_as_root_list_patches() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: msg/us/place.bin\n  method: listpatch\n  source:\n  - name: data/place.yml\n    type: place\n",
    )
    .unwrap();
    assert!(matches!(
        manifest.native_assets(),
        Err(ImportError::UnsupportedMethod(method)) if method == "root-listpatch/place"
    ));
}

#[test]
fn translates_kh2_message_patch_with_an_explicit_language() {
    let manifest = parse(b"title: Synthetic\nassets:\n- name: msg/us/sys.bar\n  method: binarc\n  source:\n  - name: sys\n    type: list\n    method: kh2msg\n    source:\n    - name: data/messages.yml\n      language: en\n").unwrap();
    assert!(manifest.unsupported_methods().is_empty());
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        tree.entries[0].selector,
        NativeSelector::Named {
            kind: 2,
            name: "sys".into()
        }
    );
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::MessagePatch {
            language: NativeMessageLanguage::En,
            sources
        } if *sources == ["data/messages.yml"]
    ));

    for language in ["", "unknown"] {
        let field = if language.is_empty() {
            String::new()
        } else {
            format!("      language: {language}\n")
        };
        let yaml = format!(
            "title: Synthetic\nassets:\n- name: msg/us/sys.bar\n  method: binarc\n  source:\n  - name: sys\n    type: list\n    method: kh2msg\n    source:\n    - name: data/messages.yml\n{field}"
        );
        assert!(parse(yaml.as_bytes()).unwrap().native_assets().is_err());
    }
}

#[test]
fn translates_spawnpoint_recipe_and_rejects_wrong_entry_type() {
    let supported = parse(
        b"title: Synthetic\nassets:\n- name: ard/wi03.ard\n  method: binarc\n  source:\n  - name: b_40\n    type: AreaDataSpawn\n    method: spawnpoint\n    source:\n    - name: data/b_40.yml\n",
    )
    .unwrap();
    assert!(supported.unsupported_methods().is_empty());
    let assets = supported.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        tree.entries[0].selector,
        NativeSelector::Named {
            kind: 12,
            name: "b_40".into()
        }
    );
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::SpawnPoint { source } if source == "data/b_40.yml"
    ));

    let wrong = parse(
        b"title: Synthetic\nassets:\n- name: ard/wi03.ard\n  method: binarc\n  source:\n  - name: b_40\n    type: Binary\n    method: spawnpoint\n    source:\n    - name: data/b_40.yml\n",
    )
    .unwrap();
    assert!(wrong.native_assets().is_err());
}

#[test]
fn translates_ordered_area_data_script_sources() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: ard/us/hb01.ard\n  method: binarc\n  source:\n  - name: evt\n    type: AreaDataScript\n    method: areadatascript\n    source:\n    - name: scripts/base.asm\n    - name: scripts/override.yml\n",
    )
    .unwrap();
    assert!(manifest.unsupported_methods().is_empty());
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        tree.entries[0].selector,
        NativeSelector::Named {
            kind: 13,
            name: "evt".into()
        }
    );
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::AreaDataScript { sources }
            if sources == &["scripts/base.asm", "scripts/override.yml"]
    ));
}

#[test]
fn translates_ordered_synthesis_sources_and_rejects_mismatches() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: reci\n    type: Synthesis\n    method: synthpatch\n    source:\n    - name: synthesis/base.yml\n      type: recipe\n    - name: synthesis/override.yml\n      type: recipe\n",
    )
    .unwrap();
    assert!(manifest.unsupported_methods().is_empty());
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        tree.entries[0].selector,
        NativeSelector::Named {
            kind: 45,
            name: "reci".into()
        }
    );
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::SynthesisPatch {
            kind: NativeSynthesisPatchKind::Recipe,
            sources
        } if sources == &["synthesis/base.yml", "synthesis/override.yml"]
    ));

    for invalid in [
        b"title: Synthetic\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: reci\n    type: List\n    method: synthpatch\n    source:\n    - name: synthesis/base.yml\n      type: recipe\n".as_slice(),
        b"title: Synthetic\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: cond\n    type: Synthesis\n    method: synthpatch\n    source:\n    - name: synthesis/base.yml\n      type: recipe\n".as_slice(),
        b"title: Synthetic\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: other\n    type: Synthesis\n    method: synthpatch\n    source:\n    - name: synthesis/base.yml\n      type: recipe\n".as_slice(),
    ] {
        assert!(parse(invalid).unwrap().native_assets().is_err());
    }
}

#[test]
fn translates_root_synthesis_sources_and_accepts_public_root_metadata() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: synthesis.bin\n  method: synthpatch\n  language: en\n  isSwizzled: false\n  index: 0\n  source:\n  - name: synthesis/base.yml\n    type: recipe\n  - name: synthesis/override.yml\n    type: recipe\n",
    )
    .unwrap();
    assert!(manifest.unsupported_methods().is_empty());
    assert!(manifest.copy_blockers().is_empty());
    let assets = manifest.native_assets().unwrap();
    assert!(matches!(
        &assets[0].action,
        NativeAction::SynthesisPatch {
            kind: NativeSynthesisPatchKind::Recipe,
            sources
        } if sources == &["synthesis/base.yml", "synthesis/override.yml"]
    ));

    let mixed = parse(
        b"title: Synthetic\nassets:\n- name: synthesis.bin\n  method: synthpatch\n  source:\n  - name: synthesis/recipe.yml\n    type: recipe\n  - name: synthesis/level.yml\n    type: level\n",
    )
    .unwrap();
    assert!(mixed.native_assets().is_err());
}

#[test]
fn translates_ordered_kh1_ard_resources_and_bar_alias() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source:\n  - name: data/z-first.yml\n  - name: data/a-second.yml\n- name: archive.bin\n  method: bar\n  source:\n  - name: data\n    type: Binary\n    method: copy\n    source:\n    - name: data/replacement.bin\n",
    )
    .unwrap();
    assert!(manifest.unsupported_methods().is_empty());
    let assets = manifest.native_assets().unwrap();
    assert!(matches!(
        &assets[0].action,
        NativeAction::Kh1ArdResource { sources }
            if sources == &["data/z-first.yml", "data/a-second.yml"]
    ));
    assert!(matches!(&assets[1].action, NativeAction::Archive(_)));

    for invalid in [
        b"title: Synthetic\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source: []\n".as_slice(),
        b"title: Synthetic\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source:\n  - name: data/edit.yml\n    type: list\n",
        b"title: Synthetic\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source:\n  - name: data/edit.yml\n    method: copy\n",
    ] {
        assert!(parse(invalid)
            .and_then(|manifest| manifest.native_assets())
            .is_err());
    }
}

#[test]
fn translates_bdscript_at_archive_and_root_scope() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: test\n    type: Bdx\n    method: bdscript\n    source:\n    - name: scripts/test.bdscript\n- name: scripts/direct.bdx\n  method: bdscript\n  source:\n  - name: scripts/direct.bdscript\n",
    )
    .unwrap();
    assert!(manifest.unsupported_methods().is_empty());
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Archive(tree) = &assets[0].action else {
        panic!("expected archive tree");
    };
    assert_eq!(
        tree.entries[0].selector,
        NativeSelector::Named {
            kind: 3,
            name: "test".into()
        }
    );
    assert!(matches!(
        &tree.entries[0].action,
        NativeAction::BdScript(source) if source == "scripts/test.bdscript"
    ));
    assert!(matches!(
        &assets[1].action,
        NativeAction::BdScript(source) if source == "scripts/direct.bdscript"
    ));

    for invalid in [
        b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: test\n    type: Binary\n    method: bdscript\n    source:\n    - name: scripts/test.bdscript\n".as_slice(),
        b"title: Synthetic\nassets:\n- name: scripts/direct.bdx\n  method: bdscript\n  source: []\n",
    ] {
        assert!(parse(invalid)
            .and_then(|manifest| manifest.native_assets())
            .is_err());
    }
}

#[test]
fn translates_imgd_and_fac_recipes_with_swizzle_metadata() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: image/example.imd\n  method: imgd\n  source:\n  - name: images/example.png\n    highdef: images/example-hd.png\n    isSwizzled: true\n- name: image/group.fac\n  method: fac\n  source:\n  - name: images/first.png\n  - name: images/second.imd\n",
    )
    .unwrap();
    assert!(manifest.unsupported_methods().is_empty());
    let assets = manifest.native_assets().unwrap();
    assert!(matches!(
        &assets[0].action,
        NativeAction::Imgd(NativeImageSource { path, swizzled })
            if path == "images/example-hd.png" && *swizzled
    ));
    assert!(matches!(
        &assets[1].action,
        NativeAction::Fac(images)
            if images.len() == 2
                && images[0].path == "images/first.png"
                && images[1].path == "images/second.imd"
    ));

    for invalid in [
        b"title: Synthetic\nassets:\n- name: image.imd\n  method: imgd\n  source: []\n".as_slice(),
        b"title: Synthetic\nassets:\n- name: image.fac\n  method: fac\n  source:\n  - name: image.png\n    language: en\n",
    ] {
        assert!(parse(invalid)
            .and_then(|manifest| manifest.native_assets())
            .is_err());
    }
}

#[test]
fn imgz_zero_and_omitted_indices_continue_the_source_cursor() {
    let manifest = parse(
        b"title: Synthetic\nassets:\n- name: image/example.imz\n  method: imgz\n  source:\n  - name: images/first.png\n  - name: images/second.png\n    highdef: images/second-hd.png\n    index: 0\n  - name: images/fifth.png\n    index: 4\n  - name: images/sixth.png\n",
    )
    .unwrap();
    let assets = manifest.native_assets().unwrap();
    let NativeAction::Imgz(images) = &assets[0].action else {
        panic!("expected IMGZ recipe");
    };
    assert_eq!(
        images.iter().map(|image| image.index).collect::<Vec<_>>(),
        [0, 1, 4, 5]
    );
    assert_eq!(images[1].image.path, "images/second-hd.png");
}
