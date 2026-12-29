use moogle_domain::{
    ArchiveEntrySelector, AssetTarget, Digest, ModId, PatchAction, PatchOperation, PatchPlan,
    VirtualPath,
};
use moogle_formats_bar::{Selector as BarSelector, read_entry_bounded};
use moogle_transaction::{FileInstaller, InstallControl};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Cursor;

use super::content::{MapProvider, Provider};
use super::fixture::{
    Fixture, Kh2Fixture, bar_fixture, fixture_pair, plaintext_bar_pair, plaintext_pair_with_bar,
};
use super::operations::{
    archive_operation, ard_resource_patch_operation, operation, partitioned_operation,
};
use super::tables::{root_synthesis_recipe_patch_operation, synthesis_recipe_table_fixture};
use crate::error::Error;
use crate::games::{KH1_GAME, KH2_GAME};
use crate::lua_backend;
use crate::lua_backend::fixture::synthetic_amd64_dll;

#[test]
fn missing_direct_files_become_panacea_overlays_but_conditional_targets_are_skipped() {
    let fixture = Fixture::new();
    let required =
        PatchPlan::new(fixture.id, vec![operation("new/path/data.bin", b"overlay")]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&required, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert_eq!(overlays.len(), 1);
    assert_eq!(
        overlays[0].destination,
        ".moogle-panacea/kh1/new/path/data.bin"
    );

    let precedence = PatchPlan::new(
        fixture.id,
        vec![
            operation("new/path/shared.bin", b"low"),
            operation("NEW/path/shared.bin", b"high"),
        ],
    )
    .unwrap();
    let (_, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&precedence, false, false, &mut |_| true)
        .unwrap();
    assert_eq!(overlays.len(), 1);
    let lua_backend::OverlayContent::Direct(content) = &overlays[0].content else {
        panic!("expected direct overlay");
    };
    assert_eq!(content.digest, Digest::new(Sha256::digest(b"high").into()));

    let conditional = PatchPlan::new_with_optional_targets(
        fixture.id,
        vec![operation("new/path/optional.bin", b"unused")],
        vec![0],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&conditional, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(overlays.is_empty());

    let existing =
        PatchPlan::new(fixture.id, vec![operation("room0.ard", b"replacement")]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&existing, false, false, &mut |_| true)
        .unwrap();
    assert_eq!(native.operations(), existing.operations());
    assert!(overlays.is_empty());

    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&existing, true, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert_eq!(overlays.len(), 1);
    assert_eq!(overlays[0].destination, ".moogle-panacea/kh1/room0.ard");
}

#[test]
fn panacea_data_overlay_is_streamed_installed_and_restored_in_one_transaction() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\n\nenable_cache=True\n";
    fs::write(fixture.game.join(lua_backend::PANACEA_RUNTIME), &panacea).unwrap();
    fs::write(fixture.game.join("panacea_settings.txt"), settings).unwrap();

    let bytes = b"new virtual asset";
    let plan = PatchPlan::new(fixture.id, vec![operation("new/virtual/asset.bin", bytes)]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    let reviewed = lua_backend::inspect_installation(
        &fixture.game,
        &[],
        KH1_GAME,
        &lua_backend::BackendInputs::new(&[], &[], &overlays),
        &mut |_| true,
    )
    .unwrap();
    let provider = Provider(bytes);
    let runtime = lua_backend::BackendFiles::prepare_existing(
        &fixture.game,
        KH1_GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let destination = fixture
        .game
        .join(".moogle-panacea/kh1/new/virtual/asset.bin");
    assert_eq!(fs::read(&destination).unwrap(), bytes);
    assert_eq!(
        fs::read(fixture.game.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    assert!(
        fs::read_to_string(fixture.game.join("panacea_settings.txt"))
            .unwrap()
            .contains(".moogle-panacea")
    );

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(
        fs::read(fixture.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(
        fs::read(fixture.game.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    fixture.assert_original();
}

#[test]
fn panacea_profile_cache_keeps_payload_outside_the_game_transaction() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\n\nenable_cache=True\n";
    fs::write(fixture.game.join(lua_backend::PANACEA_RUNTIME), &panacea).unwrap();
    fs::write(fixture.game.join("panacea_settings.txt"), settings).unwrap();

    let bytes = b"cached virtual asset";
    let plan = PatchPlan::new(fixture.id, vec![operation("new/virtual/asset.bin", bytes)]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    let reviewed = lua_backend::inspect_installation(
        &fixture.game,
        &[],
        KH1_GAME,
        &lua_backend::BackendInputs::new(&[], &[], &overlays),
        &mut |_| true,
    )
    .unwrap();
    let provider = Provider(bytes);
    let cache = fixture.stage.join("profile-cache");
    let selection = Digest::new([0x42; 32]);
    let runtime = lua_backend::BackendFiles::prepare_existing(
        &fixture.game,
        KH1_GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays).with_profile_cache(&cache, selection),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    assert_eq!(built.build().changes.len(), 1);
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let cached = cache
        .join(selection.to_string())
        .join("content/kh1/new/virtual/asset.bin");
    assert_eq!(fs::read(&cached).unwrap(), bytes);
    assert!(
        !fixture
            .game
            .join(".moogle-panacea/kh1/new/virtual/asset.bin")
            .exists()
    );
    let active_settings = fs::read_to_string(fixture.game.join("panacea_settings.txt")).unwrap();
    assert!(active_settings.contains(&selection.to_string()));
    assert!(active_settings.contains("profile-cache"));
    assert!(lua_backend::verify_profile_cache(&cache, selection, &mut |_| true).unwrap());
    let mut changed = fs::read(&cached).unwrap();
    changed[0] ^= 0xff;
    fs::write(&cached, &changed).unwrap();
    assert!(!lua_backend::verify_profile_cache(&cache, selection, &mut |_| true).unwrap());
    fs::write(&cached, bytes).unwrap();
    // Cancelling is not evidence of damage and must not trigger a rebuild.
    assert!(matches!(
        lua_backend::verify_profile_cache(&cache, selection, &mut |_| false),
        Err(Error::Cancelled)
    ));

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(fs::read(&cached).unwrap(), bytes);
    fixture.assert_original();
}

#[test]
fn missing_panacea_is_installed_with_overlay_and_fully_restored() {
    let fixture = Fixture::new();
    let bytes = b"new virtual asset";
    let plan = PatchPlan::new(fixture.id, vec![operation("new/virtual/asset.bin", bytes)]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    let reviewed = lua_backend::inspect_installation(
        &fixture.game,
        &[],
        KH1_GAME,
        &lua_backend::BackendInputs::new(&[], &[], &overlays),
        &mut |_| true,
    )
    .unwrap();
    assert!(reviewed.requires_panacea_install());
    assert!(reviewed.replacement_files().is_empty());

    let provider = Provider(bytes);
    let runtime = lua_backend::BackendFiles::synthetic_managed_panacea(
        &fixture.game,
        KH1_GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let destination = fixture
        .game
        .join(".moogle-panacea/kh1/new/virtual/asset.bin");
    assert_eq!(fs::read(&destination).unwrap(), bytes);
    assert!(fixture.game.join(lua_backend::PANACEA_RUNTIME).is_file());
    assert!(fixture.game.join("dependencies/bass.dll").is_file());
    assert!(
        fs::read_to_string(fixture.game.join("panacea_settings.txt"))
            .unwrap()
            .contains(".moogle-panacea")
    );

    let mut installer = FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap();
    installer
        .verify_committed(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    let journal = installer
        .transactions()
        .unwrap()
        .into_iter()
        .find(|journal| journal.id == transaction)
        .unwrap();
    let managed = journal
        .entries
        .iter()
        .map(|entry| {
            (
                entry.destination.as_path().to_string_lossy().into_owned(),
                entry.original_digest,
            )
        })
        .collect::<Vec<_>>();
    let managed_review = lua_backend::inspect_installation(
        &fixture.game,
        &managed,
        KH1_GAME,
        &lua_backend::BackendInputs::new(&[], &[], &overlays),
        &mut |_| true,
    )
    .unwrap();
    assert!(managed_review.requires_panacea_install());
    assert!(!managed_review.reuses_existing_runtime());
    assert_eq!(managed_review.originals(), reviewed.originals());
    assert_eq!(
        managed_review.runtime_identity(),
        reviewed.runtime_identity()
    );

    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(installer);
    assert!(!destination.exists());
    assert!(!fixture.game.join(lua_backend::PANACEA_RUNTIME).exists());
    assert!(!fixture.game.join("dependencies/bass.dll").exists());
    assert!(!fixture.game.join("panacea_settings.txt").exists());
    fixture.assert_original();
}

#[test]
fn missing_constructible_root_bar_is_prepared_installed_and_restored_as_an_overlay() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\n\nenable_cache=True\n";
    fs::write(fixture.game.join(lua_backend::PANACEA_RUNTIME), &panacea).unwrap();
    fs::write(fixture.game.join("panacea_settings.txt"), settings).unwrap();

    let payload = b"new root BAR entry";
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "new/root.bar",
            ArchiveEntrySelector::Named {
                kind: 7,
                name: *b"NEW0",
            },
            payload,
        )],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        overlays[0].content,
        lua_backend::OverlayContent::Archive { base: None, .. }
    ));
    let reviewed = lua_backend::inspect_installation(
        &fixture.game,
        &[],
        KH1_GAME,
        &lua_backend::BackendInputs::new(&[], &[], &overlays),
        &mut |_| true,
    )
    .unwrap();
    let provider = Provider(payload);
    let runtime = lua_backend::BackendFiles::prepare_existing(
        &fixture.game,
        KH1_GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let destination = fixture.game.join(".moogle-panacea/kh1/new/root.bar");
    let bytes = fs::read(&destination).unwrap();
    let length = bytes.len() as u64;
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(bytes),
            length,
            BarSelector::Named {
                kind: 7,
                name: *b"NEW0",
            },
            1024,
            &|| false,
        )
        .unwrap(),
        payload
    );

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(
        fs::read(fixture.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(
        fs::read(fixture.game.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    fixture.assert_original();
}

#[test]
fn existing_root_bar_recipe_is_materialized_as_an_overlay_without_rebuilding_packages() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    fs::write(fixture.game.join(lua_backend::PANACEA_RUNTIME), &panacea).unwrap();
    fs::write(
        fixture.game.join("panacea_settings.txt"),
        b"mod_path=C:\\user-mods\n",
    )
    .unwrap();

    let original = plaintext_bar_pair("room0.ard");
    let hed_path = fixture.game.join("Image/dt/kh1_first.hed");
    let pkg_path = fixture.game.join("Image/dt/kh1_first.pkg");
    fs::write(&hed_path, &original.0).unwrap();
    fs::write(&pkg_path, &original.1).unwrap();
    let replacement = b"overlay-two";
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(1),
            replacement,
        )],
    )
    .unwrap();
    let adapter = fixture.adapter();
    let (native, overlays) = adapter
        .partition_panacea_overlays(&plan, true, true, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        &overlays[0].content,
        lua_backend::OverlayContent::OriginalArchive { .. }
    ));

    let provider = Provider(replacement);
    let reviewed = lua_backend::inspect_installation(
        &fixture.game,
        &[],
        KH1_GAME,
        &lua_backend::BackendInputs::new(&[], &[], &overlays),
        &mut |_| true,
    )
    .unwrap();
    let runtime = lua_backend::BackendFiles::prepare_existing(
        &fixture.game,
        KH1_GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays).with_originals(&adapter),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = adapter
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    assert_eq!(fs::read(&hed_path).unwrap(), original.0);
    assert_eq!(fs::read(&pkg_path).unwrap(), original.1);
    let destination = fixture.game.join(".moogle-panacea/kh1/room0.ard");
    let bytes = fs::read(&destination).unwrap();
    let length = bytes.len() as u64;
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(&bytes),
            length,
            BarSelector::Position(0),
            1024,
            &|| false,
        )
        .unwrap(),
        b"old1"
    );
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(bytes),
            length,
            BarSelector::Position(1),
            1024,
            &|| false,
        )
        .unwrap(),
        replacement
    );

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(fs::read(hed_path).unwrap(), original.0);
    assert_eq!(fs::read(pkg_path).unwrap(), original.1);
}

#[test]
fn existing_root_list_patches_are_materialized_as_one_overlay_without_rebuilding_packages() {
    const YAML: &[u8] = b"- Id: 7\n  Unlock: FreeDevelopment3\n  Rank: 9\n  Item: 321\n";
    let fixture = Kh2Fixture::new();
    fs::write(
        fixture.game.join(lua_backend::PANACEA_RUNTIME),
        synthetic_amd64_dll(0x31),
    )
    .unwrap();
    fs::write(
        fixture.game.join("panacea_settings.txt"),
        b"mod_path=C:\\user-mods\n",
    )
    .unwrap();

    let original = plaintext_pair_with_bar("synthesis.bin", &synthesis_recipe_table_fixture());
    let hed_path = fixture.game.join("Image/dt/kh2_first.hed");
    let pkg_path = fixture.game.join("Image/dt/kh2_first.pkg");
    fs::write(&hed_path, &original.0).unwrap();
    fs::write(&pkg_path, &original.1).unwrap();
    let operation = root_synthesis_recipe_patch_operation(YAML);
    let plan = PatchPlan::new(fixture.id, vec![operation.clone(), operation]).unwrap();
    let adapter = fixture.adapter();
    let (native, overlays) = adapter
        .partition_panacea_overlays(&plan, true, true, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        &overlays[0].content,
        lua_backend::OverlayContent::OriginalListPatch { patches, .. } if patches.len() == 2
    ));

    let provider = Provider(YAML);
    let reviewed = lua_backend::inspect_installation(
        &fixture.game,
        &[],
        KH2_GAME,
        &lua_backend::BackendInputs::new(&[], &[], &overlays),
        &mut |_| true,
    )
    .unwrap();
    let runtime = lua_backend::BackendFiles::prepare_existing(
        &fixture.game,
        KH2_GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays).with_originals(&adapter),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = adapter
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    assert_eq!(fs::read(&hed_path).unwrap(), original.0);
    assert_eq!(fs::read(&pkg_path).unwrap(), original.1);
    let destination = fixture.game.join(".moogle-panacea/kh2/synthesis.bin");
    let table = fs::read(&destination).unwrap();
    assert_eq!(u16::from_le_bytes(table[16..18].try_into().unwrap()), 7);
    assert_eq!(table[18], 3);
    assert_eq!(table[19], 9);
    assert_eq!(u16::from_le_bytes(table[20..22].try_into().unwrap()), 321);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(fs::read(hed_path).unwrap(), original.0);
    assert_eq!(fs::read(pkg_path).unwrap(), original.1);
}

#[test]
fn copy_original_is_materialized_as_an_overlay_without_rebuilding_packages() {
    let fixture = Fixture::new();
    fs::write(
        fixture.game.join(lua_backend::PANACEA_RUNTIME),
        synthetic_amd64_dll(0x31),
    )
    .unwrap();
    fs::write(
        fixture.game.join("panacea_settings.txt"),
        b"mod_path=C:\\user-mods\n",
    )
    .unwrap();
    let source_pkg = fixture.game.join("Image/dt/kh1_second.pkg");
    let mut source_bytes = fs::read(&source_pkg).unwrap();
    source_bytes[64..68].fill(0xc3);
    fs::write(&source_pkg, &source_bytes).unwrap();
    let target_hed = fixture.game.join("Image/dt/kh1_first.hed");
    let target_pkg = fixture.game.join("Image/dt/kh1_first.pkg");
    let original_hed = fs::read(&target_hed).unwrap();
    let original_pkg = fs::read(&target_pkg).unwrap();

    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: ModId::new("test.original-overlay").unwrap(),
            target: AssetTarget::Path(VirtualPath::new("room0.ard").unwrap()),
            action: PatchAction::CopyOriginal(AssetTarget::Path(
                VirtualPath::new("room1.ard").unwrap(),
            )),
        }],
    )
    .unwrap();
    let adapter = fixture.adapter();
    let expected = adapter
        .read_original_asset(
            &AssetTarget::Path(VirtualPath::new("room1.ard").unwrap()),
            &mut |_| true,
        )
        .unwrap();
    let (native, overlays) = adapter
        .partition_panacea_overlays(&plan, true, true, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        &overlays[0].content,
        lua_backend::OverlayContent::Original(_)
    ));

    let provider = Provider(b"");
    let reviewed = lua_backend::inspect_installation(
        &fixture.game,
        &[],
        KH1_GAME,
        &lua_backend::BackendInputs::new(&[], &[], &overlays),
        &mut |_| true,
    )
    .unwrap();
    let runtime = lua_backend::BackendFiles::prepare_existing(
        &fixture.game,
        KH1_GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays).with_originals(&adapter),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = adapter
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    assert_eq!(fs::read(&target_hed).unwrap(), original_hed);
    assert_eq!(fs::read(&target_pkg).unwrap(), original_pkg);
    assert_eq!(fs::read(&source_pkg).unwrap(), source_bytes);
    let destination = fixture.game.join(".moogle-panacea/kh1/room0.ard");
    assert_eq!(fs::read(&destination).unwrap(), expected);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(fs::read(target_hed).unwrap(), original_hed);
    assert_eq!(fs::read(target_pkg).unwrap(), original_pkg);
    assert_eq!(fs::read(source_pkg).unwrap(), source_bytes);
}

#[test]
fn legacy_container_snapshots_keep_derived_operations_in_the_native_plan() {
    let fixture = Fixture::new();
    let copy = PatchOperation {
        source_mod: ModId::new("test.original-native").unwrap(),
        target: AssetTarget::Path(VirtualPath::new("room0.ard").unwrap()),
        action: PatchAction::CopyOriginal(AssetTarget::Path(
            VirtualPath::new("room1.ard").unwrap(),
        )),
    };
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            copy,
            ard_resource_patch_operation(
                "test.ard-native",
                &[("content/resources.yml", b"- Index: 0\n  Name: new.mdls\n")],
            ),
        ],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, true, false, &mut |_| true)
        .unwrap();
    assert_eq!(native.operations().len(), 2);
    assert!(overlays.is_empty());
}

#[test]
fn missing_root_bar_recipe_can_use_a_preceding_verified_replacement_as_its_base() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    fs::write(fixture.game.join(lua_backend::PANACEA_RUNTIME), &panacea).unwrap();
    fs::write(
        fixture.game.join("panacea_settings.txt"),
        b"mod_path=C:\\user-mods\n",
    )
    .unwrap();

    let original_bar = bar_fixture();
    let replacement = b"updated second entry";
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            operation("new/with-base.bar", &original_bar),
            archive_operation(
                "new/with-base.bar",
                ArchiveEntrySelector::Position(1),
                replacement,
            ),
        ],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        &overlays[0].content,
        lua_backend::OverlayContent::Archive { base: Some(_), .. }
    ));
    let provider = MapProvider(vec![
        ("content/voice".into(), original_bar),
        ("content/archive-entry".into(), replacement.to_vec()),
    ]);
    let reviewed = lua_backend::inspect_installation(
        &fixture.game,
        &[],
        KH1_GAME,
        &lua_backend::BackendInputs::new(&[], &[], &overlays),
        &mut |_| true,
    )
    .unwrap();
    let runtime = lua_backend::BackendFiles::prepare_existing(
        &fixture.game,
        KH1_GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let destination = fixture.game.join(".moogle-panacea/kh1/new/with-base.bar");
    let bytes = fs::read(&destination).unwrap();
    let length = bytes.len() as u64;
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(&bytes),
            length,
            BarSelector::Position(0),
            1024,
            &|| false,
        )
        .unwrap(),
        b"old1"
    );
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(bytes),
            length,
            BarSelector::Position(1),
            1024,
            &|| false,
        )
        .unwrap(),
        replacement
    );

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(
        fs::read(fixture.game.join(lua_backend::PANACEA_RUNTIME)).unwrap(),
        panacea
    );
    fixture.assert_original();
}

#[test]
fn missing_root_bar_that_needs_an_existing_entry_fails_closed() {
    let fixture = Fixture::new();
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "new/root.bar",
            ArchiveEntrySelector::Position(0),
            b"replacement",
        )],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    assert_eq!(native.operations(), plan.operations());
    assert!(overlays.is_empty());
    assert!(matches!(
        fixture.adapter().validate_plan(&native, &mut |_| true),
        Err(Error::Missing(_))
    ));
    fixture.assert_original();
}

/// A copy of `kh2_room0.ard` or of one of its HD parts.
fn copy_operation(target: &str, source: &str) -> PatchOperation {
    let path = |value: &str| AssetTarget::Path(VirtualPath::new(value).unwrap());
    PatchOperation {
        source_mod: ModId::new("test.copy").unwrap(),
        target: path(target),
        action: PatchAction::CopyOriginal(path(source)),
    }
}

#[test]
fn original_files_can_be_copied_to_new_names() {
    let fixture = Kh2Fixture::new();
    let part = "remastered/kh2_room0.ard/voice.bin";
    let new_part = "remastered/obj/new.a.us/se/obj/se502";
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            copy_operation("obj/new.a.us", "kh2_room0.ard"),
            copy_operation(new_part, part),
        ],
    )
    .unwrap();
    let adapter = fixture.adapter();
    let (native, overlays) = adapter
        .partition_panacea_overlays(&plan, true, true, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    let destinations = overlays.iter().map(|overlay| overlay.destination.as_str());
    assert!(destinations.eq([
        ".moogle-panacea/kh2/obj/new.a.us",
        ".moogle-panacea/kh2/remastered/obj/new.a.us/se/obj/se502"
    ]));

    // The packages have changes, so they cannot be copied.
    let (native, _) = adapter
        .partition_panacea_overlays(&plan, true, false, &mut |_| true)
        .unwrap();
    assert_eq!(native.operations().len(), 2);
}

#[test]
fn changes_for_a_language_that_the_game_does_not_have_are_skipped() {
    let fixture = Kh2Fixture::new();
    let (hed, pkg) = plaintext_bar_pair("ard/us/al11.ard");
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), hed).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), pkg).unwrap();
    let entry = ArchiveEntrySelector::Position(0);
    let change = |path: &str| archive_operation(path, entry.clone(), b"new");
    let split = |operations| {
        let plan = PatchPlan::new(fixture.id, operations).unwrap();
        fixture
            .adapter()
            .partition_panacea_overlays(&plan, true, true, &mut |_| true)
            .unwrap()
    };
    let (native, overlays) = split(vec![
        change("ard/jp/al11.ard"),
        change("ard/al11.ard"),
        change("ard/us/al11.ard"),
        copy_operation("remastered/ard/jp/al11.ard/a.png", "ard/us/al11.ard"),
        copy_operation("ard/new.ard", "ard/fr/al11.ard"),
    ]);
    assert!(native.operations().is_empty());
    assert_eq!(overlays.len(), 1);
    assert_eq!(
        overlays[0].destination,
        ".moogle-panacea/kh2/ard/us/al11.ard"
    );

    // No version of the game has this one: it is an error of the mod.
    let (native, _) = split(vec![change("ard/jp/other.ard")]);
    assert_eq!(native.operations().len(), 1);
}

#[test]
fn a_change_for_a_named_package_does_not_rebuild_it() {
    let fixture = Kh2Fixture::new();
    for (package, file) in [("kh2_first", "obj/a.mdlx"), ("kh2_second", "obj/b.mdlx")] {
        let (hed, pkg) = plaintext_bar_pair(file);
        fs::write(fixture.game.join(format!("Image/dt/{package}.hed")), hed).unwrap();
        fs::write(fixture.game.join(format!("Image/dt/{package}.pkg")), pkg).unwrap();
    }
    let change = |package: &str, path: &str, bytes: &[u8]| {
        let mut operation = archive_operation(path, ArchiveEntrySelector::Position(0), bytes);
        operation.target = partitioned_operation(package, path, bytes).target;
        operation
    };
    let split = |operations, optional| {
        let plan = PatchPlan::new_with_optional_targets(fixture.id, operations, optional).unwrap();
        fixture
            .adapter()
            .partition_panacea_overlays(&plan, true, true, &mut |_| true)
            .unwrap()
    };
    let (native, overlays) = split(
        vec![
            change("kh2_first", "obj/a.mdlx", b"new"),
            // Some mods name a package that does not have the file.
            change("kh2_first", "obj/b.mdlx", b"new"),
            change("kh2_first", "obj/other.mdlx", b"new"),
        ],
        vec![2],
    );
    assert!(native.operations().is_empty());
    let sources = overlays.iter().map(|overlay| match &overlay.content {
        lua_backend::OverlayContent::OriginalArchive { source, .. } => source.clone(),
        content => panic!("expected a changed archive, found {content:?}"),
    });
    assert!(sources.eq([
        partitioned_operation("kh2_first", "obj/a.mdlx", b"").target,
        operation("obj/b.mdlx", b"").target,
    ]));

    // Panacea has one folder for all the packages, so it cannot serve two versions of a file.
    let (native, overlays) = split(
        vec![
            change("kh2_first", "obj/a.mdlx", b"one"),
            change("kh2_second", "obj/a.mdlx", b"two"),
        ],
        Vec::new(),
    );
    assert_eq!(native.operations().len(), 2);
    assert!(overlays.is_empty());
}

#[test]
fn a_part_of_a_file_is_found_in_any_of_its_packages() {
    let fixture = Fixture::new();
    for package in ["kh1_first", "kh1_second", "kh1_third"] {
        let (mut hed, pkg) = fixture_pair("shared.bin");
        // The game has some files without contents.
        if package == "kh1_first" {
            hed[24..32].fill(0);
        }
        fs::write(fixture.game.join(format!("Image/dt/{package}.hed")), hed).unwrap();
        fs::write(fixture.game.join(format!("Image/dt/{package}.pkg")), pkg).unwrap();
    }
    let part = operation("remastered/shared.bin/voice.bin", b"new");
    let plan = PatchPlan::new(fixture.id, vec![part]).unwrap();
    let split = |prefer| {
        fixture
            .adapter()
            .partition_panacea_overlays(&plan, prefer, prefer, &mut |_| true)
            .unwrap()
    };
    assert_eq!(split(true).1.len(), 1);
    assert_eq!(split(false).0.operations().len(), 1);
}
