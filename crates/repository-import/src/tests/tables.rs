//! Changes to the data tables of KH2.

use moogle_domain::{ArchiveEntryAction, ArchiveEntrySelector, ListPatchKind, PatchAction};

use super::fixture::{Repository, archive_recipe, first_action};

/// Archive, entry, type of the table, table in our packages and an example.
const TABLES: [(&str, &str, &str, ListPatchKind, &str); 23] = [
    (
        "system.bin",
        "trsr",
        "trsr",
        ListPatchKind::Kh2Treasure,
        "2: { ItemId: 347 }",
    ),
    (
        "03system.bin",
        "cmd",
        "cmd",
        ListPatchKind::Kh2Command,
        "- { Id: 1, Execute: 3 }",
    ),
    (
        "03system.bin",
        "sklt",
        "sklt",
        ListPatchKind::Kh2Skeleton,
        "- { CharacterId: 1, Bone1: 178, Bone2: 86 }",
    ),
    (
        "00battle.bin",
        "fmlv",
        "fmlv",
        ListPatchKind::Kh2FormLevel,
        "Final: [{ FormId: 5, FormLevel: 1, Ability: 578 }]",
    ),
    (
        "00battle.bin",
        "lvpm",
        "lvpm",
        ListPatchKind::Kh2LevelParams,
        "- { Level: 2, Strength: 45 }",
    ),
    (
        "00battle.bin",
        "lvup",
        "lvup",
        ListPatchKind::Kh2LevelUp,
        "Sora: { 2: { Character: Sora, Level: 2, Exp: 100 } }",
    ),
    (
        "00battle.bin",
        "bons",
        "bons",
        ListPatchKind::Kh2Bonus,
        "2: { Sora: { RewardId: 2, CharacterId: 1, HpIncrease: 10 } }",
    ),
    (
        "00battle.bin",
        "przt",
        "przt",
        ListPatchKind::Kh2Prize,
        "- { Id: 1, BigHpOrbs: 2, Item1: 99 }",
    ),
    (
        "00battle.bin",
        "btlv",
        "btlv",
        ListPatchKind::Kh2BattleLevel,
        "- { Id: 0, ProgressFlag: 4097, TwilightTown: 3 }",
    ),
    (
        "00battle.bin",
        "magc",
        "magc",
        ListPatchKind::Kh2Magic,
        "- { Id: 0, Level: 1, World: 0, Command: 99 }",
    ),
    (
        "00battle.bin",
        "limt",
        "limt",
        ListPatchKind::Kh2Limit,
        "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 99 }",
    ),
    (
        "00battle.bin",
        "vtbl",
        "vtbl",
        ListPatchKind::Kh2Voice,
        "- { Id: 26, CharacterId: 1, Priority: 1 }",
    ),
    (
        "00battle.bin",
        "enmp",
        "enmp",
        ListPatchKind::Kh2EnemyParams,
        "- { Id: 1, Level: 20, FireWeakness: 150 }",
    ),
    (
        "00battle.bin",
        "atkp",
        "atkp",
        ListPatchKind::Kh2AttackParams,
        "- { Id: 10, SubId: 3, Power: 500 }",
    ),
    (
        "12soundinfo.bar",
        "zz",
        "soundinfo",
        ListPatchKind::Kh2SoundInfo,
        "- { Index: 0, Reverb: -1, Rate: 25 }",
    ),
    (
        "03system.bin",
        "went",
        "went",
        ListPatchKind::Kh2Went,
        "Sora:\n  0: 84\n  1: 85\n",
    ),
    (
        "03system.bin",
        "memt",
        "memt",
        ListPatchKind::Kh2Member,
        "MemberIndices:\n  - Index: 0\n    Player: 1\n    Friend1: 2\n    Friend2: 3\n    FriendWorld: 4\n",
    ),
    (
        "03system.bin",
        "arif",
        "arif",
        ListPatchKind::Kh2AreaInfo,
        "End of Sea:\n  0:\n    Voice: 7\n",
    ),
    (
        "msg/us/place.bin",
        "al",
        "place",
        ListPatchKind::Kh2Place,
        "- Index: 0\n  MessageId: 1234\n  Padding: 0\n",
    ),
    (
        "00battle.bin",
        "plrp",
        "plrp",
        ListPatchKind::Kh2PlayerParams,
        "- { Id: 7, Character: 1, Ap: 200 }",
    ),
    (
        "03system.bin",
        "item",
        "item",
        ListPatchKind::Kh2Item,
        "Items: [{ Id: 1, Name: 2 }]",
    ),
    (
        "03system.bin",
        "shop",
        "shop",
        ListPatchKind::Kh2Shop,
        "ProductEntryHelpers: [{ ProductIndex: 0, ItemID: 67 }]\nValidProductEntryHelpers: [{ ProductIndex: 0, ItemID: 67 }]",
    ),
    (
        "libretto-hb.bar",
        "hb",
        "libretto",
        ListPatchKind::Kh2Libretto,
        "- { TalkMessageId: 0x1301, Type: 2, Contents: [{ CodeType: 1, Unknown: 1, TextId: 0x5501 }] }",
    ),
];

/// The bytes of an entry name, which always has four.
fn entry_name(name: &str) -> [u8; 4] {
    let mut bytes = [0; 4];
    bytes[..name.len()].copy_from_slice(name.as_bytes());
    bytes
}

#[test]
fn every_table_inside_an_archive_becomes_a_verified_recipe() {
    for (archive, entry, table, expected, patch) in TABLES {
        let repository = Repository::new(&format!(
            "title: Table\ngame: kh2\nassets:\n- name: {archive}\n  method: binarc\n  source:\n  - name: {entry}\n    type: List\n    method: listpatch\n    source:\n    - name: data/patch.yml\n      type: {table}\n"
        ))
        .file("data/patch.yml", patch);
        let recipe = archive_recipe(&repository.package(None));
        assert_eq!(
            recipe.entries[0].selector,
            ArchiveEntrySelector::Named {
                kind: 2,
                name: entry_name(entry)
            }
        );
        assert!(
            matches!(
                &recipe.entries[0].action,
                ArchiveEntryAction::ListPatch { kind, patches }
                    if *kind == expected && patches.len() == 1
            ),
            "{table}"
        );
    }
}

#[test]
fn tables_of_the_nested_preferences_become_verified_recipes() {
    for (entry, expected, patch) in [
        (
            "fmab",
            ListPatchKind::Kh2Fmab,
            "- HighJumpHeight: 178\n  AirDodgeHeight: 86\n",
        ),
        (
            "prty",
            ListPatchKind::Kh2PartyParams,
            "Sora:\n  WalkSpeed: 5.5\n",
        ),
    ] {
        let repository = Repository::new(&format!(
            "title: Nested table\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: pref\n    type: Binary\n    method: binarc\n    source:\n    - name: {entry}\n      type: List\n      method: listpatch\n      source:\n      - name: data/patch.yml\n        type: {entry}\n"
        ))
        .file("data/patch.yml", patch);
        let recipe = archive_recipe(&repository.package(None));
        assert_eq!(
            recipe.entries[0].selector,
            ArchiveEntrySelector::Named {
                kind: 1,
                name: *b"pref"
            }
        );
        let ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
            panic!("expected a nested archive");
        };
        assert_eq!(
            nested.entries[0].selector,
            ArchiveEntrySelector::Named {
                kind: 2,
                name: entry_name(entry)
            }
        );
        assert!(
            matches!(
                &nested.entries[0].action,
                ArchiveEntryAction::ListPatch { kind, patches }
                    if *kind == expected && patches.len() == 1
            ),
            "{entry}"
        );
    }
}

#[test]
fn tables_with_their_own_file_become_verified_operations() {
    for (target, table, expected, patch) in [
        (
            "00objentry.bin",
            "objentry",
            ListPatchKind::Kh2ObjectEntry,
            "1: { ModelName: CHANGED }",
        ),
        (
            "14mission.bin",
            "slct",
            ListPatchKind::Kh2Selection,
            "- Id: 1\n  ChoiceNum: 0\n  ChoiceDefault: 0\n  Choice: []\n  BaseSequence: 0\n  TitleSequence: 0\n  Information: 0\n  EntryId: 0\n  Task: 0\n  PauseMode: 0\n  Flag: 0\n  SoundPause: 0\n  Padding: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]\n",
        ),
        (
            "15jigsaw.bin",
            "jigsaw",
            ListPatchKind::Kh2Jigsaw,
            "- Picture: Heart\n  Part: 1\n  Text: 100\n",
        ),
    ] {
        let repository = Repository::new(&format!(
            "title: Root table\ngame: kh2\nassets:\n- name: {target}\n  method: listpatch\n  type: List\n  source:\n  - name: data/patch.yml\n    type: {table}\n"
        ))
        .file("data/patch.yml", patch);
        let package = repository.package(None);
        assert_eq!(package.manifest().format_version, 2);
        assert!(
            matches!(
                first_action(&package),
                PatchAction::ListPatch { kind, patches }
                    if kind == expected && patches.len() == 1
            ),
            "{table}"
        );
    }
}

#[test]
fn local_set_patch_becomes_a_verified_positional_v2_recipe() {
    let repository = Repository::new("title: Localset fixture\ngame: kh2\nassets:\n- name: 07localset.bin\n  type: list\n  method: binarc\n  source:\n  - index: 4\n    type: list\n    method: listpatch\n    source:\n    - name: data/localset.yml\n      type: localset\n")
        .file("data/localset.yml", "- { ProgramId: 0x1301, MapNumber: 1 }");
    let package = repository.package(None);
    let recipe = archive_recipe(&package);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Position(4)
    );
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: ListPatchKind::Kh2LocalSet,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn system_params_patch_becomes_a_verified_nested_v2_recipe() {
    let repository = Repository::new("title: System fixture\ngame: kh2\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: pref\n    type: Binary\n    method: binarc\n    source:\n    - name: sstm\n      type: List\n      method: listpatch\n      source:\n      - name: data/system.yml\n        type: sstm\n")
        .file("data/system.yml", "CeilingStop: 1.5\nDefenseMasterRatio: 4\n");
    let package = repository.package(None);
    let recipe = archive_recipe(&package);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 1,
            name: *b"pref"
        }
    );
    let ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
        panic!("expected nested archive recipe");
    };
    assert_eq!(
        nested.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 2,
            name: *b"sstm"
        }
    );
    assert!(matches!(
        &nested.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: ListPatchKind::Kh2SystemParams,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn synthesis_patch_becomes_a_verified_ordered_v2_recipe() {
    let repository = Repository::new("title: Synthesis fixture\ngame: kh2\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: reci\n    type: Synthesis\n    method: synthpatch\n    source:\n    - name: data/z-first.yml\n      type: recipe\n    - name: data/a-second.yml\n      type: recipe\n")
        .file("data/z-first.yml", "- { Id: 1, Item: 100 }")
        .file("data/a-second.yml", "- { Id: 1, Item: 200 }");
    let package = repository.package(None);
    let recipe = archive_recipe(&package);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 45,
            name: *b"reci"
        }
    );
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: ListPatchKind::Kh2SynthesisRecipe,
            patches
        } if patches.len() == 2
            && patches[0].path.as_str() > patches[1].path.as_str()
    ));
}

#[test]
fn root_synthesis_patch_becomes_a_verified_ordered_v2_operation() {
    let repository = Repository::new("title: Root synthesis fixture\ngame: kh2\nassets:\n- name: synthesis.bin\n  method: synthpatch\n  source:\n  - name: data/z-first.yml\n    type: recipe\n  - name: data/a-second.yml\n    type: recipe\n")
        .file("data/z-first.yml", "- { Id: 7, Item: 100 }\n")
        .file("data/a-second.yml", "- { Id: 7, Item: 200 }\n");
    let package = repository.package(None);
    let PatchAction::ListPatch { kind, patches } = first_action(&package) else {
        panic!("expected ordered root synthesis patches");
    };
    assert_eq!(kind, ListPatchKind::Kh2SynthesisRecipe);
    assert_eq!(patches.len(), 2);
    assert!(patches[0].path.as_str() > patches[1].path.as_str());
}

#[test]
fn root_object_entry_patch_preserves_multiple_source_order() {
    let repository = Repository::new("title: Ordered object fixture\ngame: kh2\nassets:\n- name: 00objentry.bin\n  method: listpatch\n  source:\n  - name: data/z-first.yml\n    type: objentry\n  - name: data/a-second.yml\n    type: objentry\n")
        .file("data/z-first.yml", "1: { ModelName: FIRST }")
        .file("data/a-second.yml", "1: { ModelName: SECOND }");
    let package = repository.package(None);
    let PatchAction::ListPatch { kind, patches } = first_action(&package) else {
        panic!("expected ordered root object patches");
    };
    assert_eq!(kind, ListPatchKind::Kh2ObjectEntry);
    assert_eq!(patches.len(), 2);
    assert!(patches[0].path.as_str() > patches[1].path.as_str());
}
