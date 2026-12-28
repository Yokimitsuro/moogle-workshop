//! Patches for the data tables of the games.

use moogle_domain::{ArchiveEntryAction, ListPatchKind, PatchAction};
use moogle_mod_package::{ManifestError, ModPackage, PackageError, PackageLimits};
use tempfile::TempDir;

use crate::fixture::{digest, first_action, verified_package, write_package};

/// A package with one patch. `operations` says SIZE and DIGEST where the real ones go.
fn patched_package(operations: &str, patch: &str) -> ModPackage {
    let manifest = format!(
        r#"format_version = 2
id = "example.table-patch"
name = "Table patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]
{operations}
"#
    )
    .replace("SIZE", &patch.len().to_string())
    .replace("DIGEST", &digest(patch.as_bytes()).to_string());
    let directory = TempDir::new().unwrap();
    verified_package(
        &directory,
        &manifest,
        &[("content/patch.yml", patch.as_bytes())],
    )
}

fn is_patch_of(action: &ArchiveEntryAction, expected: ListPatchKind) -> bool {
    matches!(
        action,
        ArchiveEntryAction::ListPatch { kind, patches }
            if *kind == expected && patches.len() == 1
    )
}

#[test]
fn every_table_inside_an_archive_is_verified() {
    for (archive, selector, table, expected, patch) in [
        (
            "system.bin",
            r#"{ by = "named", kind = 2, name = "trsr" }"#,
            "kh2_treasure",
            ListPatchKind::Kh2Treasure,
            "2: { ItemId: 347 }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "fmlv" }"#,
            "kh2_form_level",
            ListPatchKind::Kh2FormLevel,
            "Final: [{ FormId: 5, FormLevel: 1, Ability: 578 }]",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "lvpm" }"#,
            "kh2_level_params",
            ListPatchKind::Kh2LevelParams,
            "- { Level: 2, Strength: 45 }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "lvup" }"#,
            "kh2_level_up",
            ListPatchKind::Kh2LevelUp,
            "Sora: { 2: { Character: Sora, Level: 2, Exp: 100 } }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "bons" }"#,
            "kh2_bonus",
            ListPatchKind::Kh2Bonus,
            "2: { Sora: { RewardId: 2, CharacterId: 1, HpIncrease: 10 } }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "przt" }"#,
            "kh2_prize",
            ListPatchKind::Kh2Prize,
            "- { Id: 1, BigHpOrbs: 2, Item1: 99 }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "btlv" }"#,
            "kh2_battle_level",
            ListPatchKind::Kh2BattleLevel,
            "- { Id: 0, ProgressFlag: 4097, TwilightTown: 3 }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "magc" }"#,
            "kh2_magic",
            ListPatchKind::Kh2Magic,
            "- { Id: 0, Level: 1, World: 0, Command: 99 }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "limt" }"#,
            "kh2_limit",
            ListPatchKind::Kh2Limit,
            "- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 99 }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "vtbl" }"#,
            "kh2_voice",
            ListPatchKind::Kh2Voice,
            "- { Id: 26, CharacterId: 1, Priority: 1 }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "enmp" }"#,
            "kh2_enemy_params",
            ListPatchKind::Kh2EnemyParams,
            "- { Id: 1, Level: 20, FireWeakness: 150 }",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "atkp" }"#,
            "kh2_attack_params",
            ListPatchKind::Kh2AttackParams,
            "- { Id: 10, SubId: 3, Power: 500 }",
        ),
        (
            "12soundinfo.bar",
            r#"{ by = "named", kind = 2, name = "zz" }"#,
            "kh2_sound_info",
            ListPatchKind::Kh2SoundInfo,
            "- { Index: 0, Reverb: -1, Rate: 25 }",
        ),
        (
            "03system.bin",
            r#"{ by = "named", kind = 2, name = "went" }"#,
            "kh2_went",
            ListPatchKind::Kh2Went,
            "Sora:\n  0: 84\n  1: 85\n",
        ),
        (
            "03system.bin",
            r#"{ by = "named", kind = 2, name = "memt" }"#,
            "kh2_member",
            ListPatchKind::Kh2Member,
            "MemberIndices:\n  - Index: 0\n    Player: 1\n    Friend1: 2\n    Friend2: 3\n    FriendWorld: 4\n",
        ),
        (
            "03system.bin",
            r#"{ by = "named", kind = 2, name = "arif" }"#,
            "kh2_area_info",
            ListPatchKind::Kh2AreaInfo,
            "End of Sea:\n  0:\n    Voice: 7\n",
        ),
        (
            "msg/us/place.bin",
            r#"{ by = "named", kind = 2, name = "al" }"#,
            "kh2_place",
            ListPatchKind::Kh2Place,
            "- Index: 0\n  MessageId: 1234\n  Padding: 0\n",
        ),
        (
            "00battle.bin",
            r#"{ by = "named", kind = 2, name = "plrp" }"#,
            "kh2_player_params",
            ListPatchKind::Kh2PlayerParams,
            "- { Id: 7, Character: 1, Ap: 200 }",
        ),
        (
            "07localset.bin",
            r#"{ by = "position", position = 4 }"#,
            "kh2_local_set",
            ListPatchKind::Kh2LocalSet,
            "- { ProgramId: 0x1301, MapNumber: 1 }",
        ),
        (
            "03system.bin",
            r#"{ by = "named", kind = 2, name = "item" }"#,
            "kh2_item",
            ListPatchKind::Kh2Item,
            "Items: [{ Id: 1, Name: 2 }]",
        ),
        (
            "03system.bin",
            r#"{ by = "named", kind = 2, name = "shop" }"#,
            "kh2_shop",
            ListPatchKind::Kh2Shop,
            "ProductEntryHelpers: [{ ProductIndex: 0, ItemID: 67 }]",
        ),
        (
            "libretto-hb.bar",
            r#"{ by = "named", kind = 2, name = "hb" }"#,
            "kh2_libretto",
            ListPatchKind::Kh2Libretto,
            "- { TalkMessageId: 0x1301, Type: 2, Contents: [{ CodeType: 1, Unknown: 1, TextId: 0x5501 }] }",
        ),
    ] {
        let package = patched_package(
            &format!(
                r#"
[[variants.operations]]
kind = "transform"
target = {{ path = "{archive}" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {selector}
action = {{ kind = "list_patch", table = "{table}", source = "content/patch.yml", size = SIZE, sha256 = "DIGEST" }}"#
            ),
            patch,
        );
        let PatchAction::Transform(recipe) = first_action(&package) else {
            panic!("expected archive recipe");
        };
        assert!(is_patch_of(&recipe.entries[0].action, expected), "{table}");
    }
}

#[test]
fn tables_of_a_nested_archive_are_verified() {
    for (entry, table, expected, patch) in [
        (
            "sstm",
            "kh2_system_params",
            ListPatchKind::Kh2SystemParams,
            "CeilingStop: 1.5\nDefenseMasterRatio: 4\n",
        ),
        (
            "fmab",
            "kh2_fmab",
            ListPatchKind::Kh2Fmab,
            "- HighJumpHeight: 178\n  AirDodgeHeight: 86\n",
        ),
        (
            "prty",
            "kh2_party_params",
            ListPatchKind::Kh2PartyParams,
            "Sora:\n  WalkSpeed: 5.5\n",
        ),
    ] {
        let package = patched_package(
            &format!(
                r#"
[[variants.operations]]
kind = "transform"
target = {{ path = "03system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 1, name = "pref" }}

[variants.operations.recipe.entries.action]
kind = "transform"

[variants.operations.recipe.entries.action.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries.action.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "{entry}" }}
action = {{ kind = "list_patch", table = "{table}", source = "content/patch.yml", size = SIZE, sha256 = "DIGEST" }}"#
            ),
            patch,
        );
        let PatchAction::Transform(recipe) = first_action(&package) else {
            panic!("expected outer archive recipe");
        };
        let ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
            panic!("expected nested archive recipe");
        };
        assert!(is_patch_of(&nested.entries[0].action, expected), "{table}");
    }
}

#[test]
fn tables_with_their_own_file_are_verified() {
    for (target, table, expected, patch) in [
        (
            "00objentry.bin",
            "kh2_object_entry",
            ListPatchKind::Kh2ObjectEntry,
            "1: { ModelName: CHANGED }",
        ),
        (
            "14mission.bin",
            "kh2_selection",
            ListPatchKind::Kh2Selection,
            "- { Id: 1, ChoiceNum: 0 }",
        ),
        (
            "15jigsaw.bin",
            "kh2_jigsaw",
            ListPatchKind::Kh2Jigsaw,
            "- { Picture: Heart, Part: 1, Text: 100 }",
        ),
    ] {
        let package = patched_package(
            &format!(
                r#"
[[variants.operations]]
kind = "list_patch"
target = {{ path = "{target}" }}
table = "{table}"
source = "content/patch.yml"
size = SIZE
sha256 = "DIGEST""#
            ),
            patch,
        );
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
fn version_two_synthesis_patch_verifies_every_ordered_source() {
    let directory = TempDir::new().unwrap();
    let first = b"- { Id: 1, Unlock: 2 }";
    let second = b"- { Id: 1, Unlock: 3 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.synthesis-patch"
name = "Synthetic synthesis patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2"
games = ["kh2-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "transform"
target = {{ path = "mixdata.bar" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 45, name = "reci" }}
action = {{ kind = "synthesis_patch", format = "recipe", sources = [
  {{ source = "content/first.yml", size = {}, sha256 = "{}" }},
  {{ source = "content/second.yml", size = {}, sha256 = "{}" }}
] }}
"#,
        first.len(),
        digest(first),
        second.len(),
        digest(second)
    );
    let package = verified_package(
        &directory,
        &manifest,
        &[("content/first.yml", first), ("content/second.yml", second)],
    );
    let PatchAction::Transform(recipe) = first_action(&package) else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: ListPatchKind::Kh2SynthesisRecipe,
            patches
        } if patches.len() == 2
            && patches[0].path.as_str() == "content/first.yml"
            && patches[1].path.as_str() == "content/second.yml"
    ));
}

#[test]
fn version_two_area_data_script_verifies_every_ordered_source() {
    let directory = TempDir::new().unwrap();
    let first = b"Program 1\nMapScript 3\n";
    let second = b"Program 1\nMapScript 7\n";
    let manifest = format!(
        r#"format_version = 2
id = "example.area-script"
name = "Synthetic area script"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2"
games = ["kh2-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "transform"
target = {{ path = "ard/us/hb01.ard" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 13, name = "evt" }}
action = {{ kind = "area_data_script", sources = [
  {{ source = "content/first.asm", size = {}, sha256 = "{}" }},
  {{ source = "content/second.asm", size = {}, sha256 = "{}" }}
] }}
"#,
        first.len(),
        digest(first),
        second.len(),
        digest(second)
    );
    let package = verified_package(
        &directory,
        &manifest,
        &[("content/first.asm", first), ("content/second.asm", second)],
    );
    let PatchAction::Transform(recipe) = first_action(&package) else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::AreaDataScript { sources } if sources.len() == 2
    ));
}

#[test]
fn ordered_list_patch_set_is_verified_and_preserved() {
    const FIRST: &[u8] = b"0: first.mdls\n";
    const SECOND: &[u8] = b"0: second.mdls\n";
    let directory = TempDir::new().unwrap();
    let text = format!(
        r#"format_version = 2
id = "example.resources"
name = "Resource patches"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh1-pc"
games = ["kh1-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "list_patch_set"
target = {{ path = "room.ard" }}
table = "kh1_ard_resource"
sources = [
  {{ source = "content/z-first.yml", size = {}, sha256 = "{}" }},
  {{ source = "content/a-second.yml", size = {}, sha256 = "{}" }},
]
"#,
        FIRST.len(),
        digest(FIRST),
        SECOND.len(),
        digest(SECOND),
    );
    let package = verified_package(
        &directory,
        &text,
        &[
            ("content/z-first.yml", FIRST),
            ("content/a-second.yml", SECOND),
        ],
    );
    let PatchAction::ListPatch { kind, patches } = first_action(&package) else {
        panic!("expected ordered list patch set");
    };
    assert_eq!(kind, ListPatchKind::Kh1ArdResource);
    assert_eq!(patches[0].path.as_str(), "content/z-first.yml");
    assert_eq!(patches[1].path.as_str(), "content/a-second.yml");
}

#[test]
fn empty_list_patch_set_is_rejected() {
    let directory = TempDir::new().unwrap();
    let text = r#"format_version = 2
id = "example.resources"
name = "Resource patches"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh1-pc"
games = ["kh1-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "list_patch_set"
target = { path = "room.ard" }
table = "kh1_ard_resource"
sources = []
"#;
    let path = write_package(&directory, text, &[]);
    assert!(matches!(
        ModPackage::open(path, &PackageLimits::default()),
        Err(PackageError::Manifest(ManifestError::EmptyListPatchSet))
    ));
}
