//! Texts, spawn points and scripts of the maps.

use moogle_domain::{
    ArchiveEntryAction, ArchiveEntrySelector, ListPatchKind, MessageLanguage, MessagePatchKind,
    PatchAction,
};

use super::fixture::{Repository, archive_recipe, first_action};

#[test]
fn message_patch_becomes_a_verified_named_v2_recipe() {
    let repository = Repository::new("title: Message fixture\ngame: kh2\nassets:\n- name: msg/us/sys.bar\n  method: binarc\n  source:\n  - name: sys\n    type: list\n    method: kh2msg\n    source:\n    - name: data/messages.yml\n      language: en\n")
        .file("data/messages.yml", "- id: 0x10\n  en: Synthetic\n");
    let package = repository.package(None);
    let recipe = archive_recipe(&package);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 2,
            name: [b's', b'y', b's', 0]
        }
    );
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::MessagePatch {
            kind: MessagePatchKind::Kh2System {
                language: MessageLanguage::English
            },
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn spawnpoint_becomes_a_verified_named_v2_recipe() {
    let repository = Repository::new("title: Spawn fixture\ngame: kh2\nassets:\n- name: ard/wi03.ard\n  method: binarc\n  source:\n  - name: b_40\n    type: AreaDataSpawn\n    method: spawnpoint\n    source:\n    - name: data/b_40.yml\n")
        .file("data/b_40.yml", "- Type: 1\n  Id: 20\n  Entities: []\n");
    let package = repository.package(None);
    let recipe = archive_recipe(&package);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 12,
            name: *b"b_40"
        }
    );
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::SpawnPoint { source }
            if source.size > 0 && source.path.as_str().starts_with("content/source/")
    ));
}

#[test]
fn area_data_script_becomes_a_verified_ordered_v2_recipe() {
    let repository = Repository::new("title: Area script fixture\ngame: kh2\nassets:\n- name: ard/us/hb01.ard\n  method: binarc\n  source:\n  - name: evt\n    type: AreaDataScript\n    method: areadatascript\n    source:\n    - name: scripts/base.asm\n    - name: scripts/override.asm\n")
        .file("scripts/base.asm", "Program 1\nMapScript 3\n")
        .file("scripts/override.asm", "Program 1\nMapScript 7\n");
    let package = repository.package(None);
    let recipe = archive_recipe(&package);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 13,
            name: [b'e', b'v', b't', 0]
        }
    );
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::AreaDataScript { sources }
            if sources.len() == 2
                && sources.iter().all(|source| {
                    source.size > 0 && source.path.as_str().starts_with("content/source/")
                })
    ));
}

#[test]
fn kh1_ard_resource_patch_becomes_a_verified_ordered_v2_operation() {
    let repository = Repository::new("title: Resource fixture\ngame: kh1\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source:\n  - name: data/z-first.yml\n  - name: data/a-second.yml\n")
        .file("data/z-first.yml", "0: first.mdls\n")
        .file("data/a-second.yml", "0: second.mdls\n");
    let package = repository.package(None);
    let PatchAction::ListPatch { kind, patches } = first_action(&package) else {
        panic!("expected ordered root list patches");
    };
    assert_eq!(kind, ListPatchKind::Kh1ArdResource);
    assert_eq!(patches.len(), 2);
    assert!(patches[0].path.as_str() > patches[1].path.as_str());
}
