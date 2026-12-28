use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    AssetTarget, ContentRef, Digest, ListPatchKind, ModId, PatchAction, PatchOperation, PatchPlan,
    VirtualPath,
};
use moogle_transaction::{FileInstaller, InstallControl};
use sha2::{Digest as _, Sha256};
use std::fs;

use super::read::read_root_table;
use crate::error::Error;
use crate::tests::content::Provider;
use crate::tests::fixture::{Kh2Fixture, plaintext_pair_with_bar, put};

fn player_params_table_fixture() -> Vec<u8> {
    const ENTRY_BYTES: usize = 128;
    let mut table = vec![0_u8; 8 + 2 * ENTRY_BYTES];
    put(&mut table, 0, 1);
    put(&mut table, 4, 2);
    for (index, (character, id, marker)) in [(1_u8, 7_u16, 0x11_u8), (2, 8, 0x22)]
        .into_iter()
        .enumerate()
    {
        let offset = 8 + index * ENTRY_BYTES;
        table[offset..offset + 2].copy_from_slice(&id.to_le_bytes());
        table[offset + 2] = character;
        table[offset + 3..offset + ENTRY_BYTES].fill(marker);
        for item in 0..32 {
            let at = offset + 12 + item * 2;
            table[at..at + 2].copy_from_slice(&(100 + item as u16).to_le_bytes());
        }
    }
    table
}

fn player_params_bar_fixture() -> Vec<u8> {
    let table = player_params_table_fixture();
    let mut battle = vec![0_u8; 128 + table.len()];
    battle[..4].copy_from_slice(b"BAR\x01");
    put(&mut battle, 4, 1);
    battle[16..18].copy_from_slice(&2_u16.to_le_bytes());
    battle[20..24].copy_from_slice(b"plrp");
    put(&mut battle, 24, 128);
    put(&mut battle, 28, table.len() as u32);
    battle[128..].copy_from_slice(&table);
    battle
}

fn player_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.player-params").unwrap(),
        path: VirtualPath::new("content/plrp.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"plrp",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2PlayerParams,
                    patches: vec![content],
                },
            }],
        }),
    }
}

#[test]
fn kh2_player_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 7, Character: 1, Ap: 200 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &player_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![player_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let table = read_root_table(&fixture, *b"plrp");
    assert_eq!(table[8 + 5], 200);
    assert_eq!(&table[..8 + 5], &player_params_table_fixture()[..8 + 5]);
    assert_eq!(&table[8 + 6..], &player_params_table_fixture()[8 + 6..]);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn player_params_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- { Id: 7, Character: 1, Ap: 2 }";
    let fixture = Kh2Fixture::new();
    let mut wrong_selector = player_params_patch_operation("00battle.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"prty",
    };
    for operation in [
        player_params_patch_operation("03system.bin", YAML),
        wrong_selector,
    ] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("00battle.bin", &player_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![player_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}
