use moogle_domain::{
    AssetTarget, ContentRef, Digest, ModId, PatchAction, PatchOperation, PatchPlan, VirtualPath,
};
use moogle_transaction::{FileInstaller, InstallControl, InstallEvent};
use sha2::{Digest as _, Sha256};
use std::fs;

use super::content::{MapProvider, Provider};
use super::fixture::Fixture;
use crate::games::KH1_GAME;
use crate::lua_backend;
use crate::prepared::PreparedBuild;

#[test]
fn lua_and_assets_share_one_recoverable_snapshot_including_a_new_script_directory() {
    for assets in [false, true] {
        let f = Fixture::new();
        let plan = if assets {
            f.plan(None)
        } else {
            PatchPlan::new(f.id, vec![]).unwrap()
        };
        let prepared = f
            .adapter()
            .prepare(
                &plan,
                &Provider(b"replacement voice"),
                &f.stage,
                &mut |_| true,
            )
            .unwrap()
            .with_lua_backend(
                lua_backend::BackendFiles::synthetic(&f.game),
                &lua_backend::inspect_installation(&f.game, &[], KH1_GAME, true, &[], &mut |_| {
                    true
                })
                .unwrap(),
                &mut |_| true,
            )
            .unwrap();
        let id = prepared
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .unwrap();
        for name in lua_backend::OWNED_FILES {
            assert!(f.game.join(name).is_file());
        }
        let mut installer = FileInstaller::open_existing(&f.game).unwrap().unwrap();
        installer
            .verify_committed(id, &mut |_| InstallControl::Continue)
            .unwrap();
        installer
            .rollback(id, &mut |_| InstallControl::Continue)
            .unwrap();
        f.assert_original();
        for name in lua_backend::OWNED_FILES {
            assert!(!f.game.join(name).exists());
        }
        assert!(!f.game.join(lua_backend::SCRIPT_DIR).exists());
    }
}

fn prepare_loader(f: &Fixture, reviewed: &lua_backend::LoaderState) -> PreparedBuild {
    f.adapter()
        .prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap()
        .with_lua_backend(
            lua_backend::BackendFiles::synthetic(&f.game),
            reviewed,
            &mut |_| true,
        )
        .unwrap()
}

fn existing_loader(f: &Fixture) -> lua_backend::LoaderState {
    fs::write(f.game.join("DBGHELP.dll"), b"original opaque loader").unwrap();
    fs::write(
        f.game.join("LuaBackend.toml"),
        b"original opaque configuration",
    )
    .unwrap();
    fs::create_dir(f.game.join("scripts")).unwrap();
    fs::write(
        f.game.join("scripts/unrelated.lua"),
        b"do not run or change",
    )
    .unwrap();
    lua_backend::inspect_installation(&f.game, &[], KH1_GAME, true, &[], &mut |_| true).unwrap()
}

pub(super) fn synthetic_amd64_dll(marker: u8) -> Vec<u8> {
    let pe_offset = 0x80_usize;
    let optional_size = 0xf0_u16;
    let mut bytes = vec![marker; pe_offset + 24 + usize::from(optional_size)];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
    bytes[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
    bytes[pe_offset + 4..pe_offset + 6].copy_from_slice(&0x8664_u16.to_le_bytes());
    bytes[pe_offset + 6..pe_offset + 8].copy_from_slice(&1_u16.to_le_bytes());
    bytes[pe_offset + 20..pe_offset + 22].copy_from_slice(&optional_size.to_le_bytes());
    bytes[pe_offset + 22..pe_offset + 24].copy_from_slice(&0x2022_u16.to_le_bytes());
    bytes[pe_offset + 24..pe_offset + 26].copy_from_slice(&0x20b_u16.to_le_bytes());
    bytes
}

#[test]
fn existing_panacea_runtime_is_preserved_while_lua_configuration_is_transactional() {
    let f = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let backend = synthetic_amd64_dll(0x62);
    let settings = b"mod_path=C:\\mods\n\nenable_cache=True\n";
    let original_config = b"original LuaBackend configuration";
    fs::write(f.game.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(f.game.join("LuaBackend.dll"), &backend).unwrap();
    fs::write(f.game.join("panacea_settings.txt"), settings).unwrap();
    fs::write(f.game.join("LuaBackend.toml"), original_config).unwrap();
    let reviewed =
        lua_backend::inspect_installation(&f.game, &[], KH1_GAME, true, &[], &mut |_| true)
            .unwrap();
    assert!(reviewed.reuses_existing_runtime());
    assert_eq!(reviewed.replacement_files(), ["LuaBackend.toml"]);

    let built = f
        .adapter()
        .prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap()
        .with_lua_backend(
            lua_backend::BackendFiles::synthetic_existing(&f.game),
            &reviewed,
            &mut |_| true,
        )
        .unwrap();
    let destinations = built
        .build()
        .changes
        .iter()
        .map(|change| change.destination.as_path().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert!(!destinations.iter().any(|path| path == "DBGHELP.dll"));
    assert!(destinations.iter().any(|path| path == "LuaBackend.toml"));
    assert!(
        destinations
            .iter()
            .any(|path| path == ".moogle-lua-kh1/profile.lua")
    );

    fs::write(f.game.join("LuaBackend.dll"), synthetic_amd64_dll(0x63)).unwrap();
    assert!(
        built
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .is_err()
    );
    assert_eq!(
        fs::read(f.game.join("LuaBackend.toml")).unwrap(),
        original_config
    );
    assert!(!f.game.join(lua_backend::SCRIPT_DIR).exists());
    fs::write(f.game.join("LuaBackend.dll"), &backend).unwrap();

    let id = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(fs::read(f.game.join("DBGHELP.dll")).unwrap(), panacea);
    assert_eq!(fs::read(f.game.join("LuaBackend.dll")).unwrap(), backend);
    assert_eq!(
        fs::read(f.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_ne!(
        fs::read(f.game.join("LuaBackend.toml")).unwrap(),
        original_config
    );

    FileInstaller::open_existing(&f.game)
        .unwrap()
        .unwrap()
        .rollback(id, &mut |_| InstallControl::Continue)
        .unwrap();
    f.assert_original();
    assert_eq!(fs::read(f.game.join("DBGHELP.dll")).unwrap(), panacea);
    assert_eq!(fs::read(f.game.join("LuaBackend.dll")).unwrap(), backend);
    assert_eq!(
        fs::read(f.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(
        fs::read(f.game.join("LuaBackend.toml")).unwrap(),
        original_config
    );
    assert!(!f.game.join(lua_backend::SCRIPT_DIR).exists());
}

#[test]
fn native_plugin_and_game_assets_share_one_recoverable_transaction() {
    let f = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let plugin_bytes = synthetic_amd64_dll(0x72);
    let companion_bytes = b"enabled=true\r\n";
    let settings = b"mod_path=C:\\user-mods\r\n\r\nenable_cache=True\r\n";
    fs::write(f.game.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(f.game.join("panacea_settings.txt"), settings).unwrap();

    let plugin_content = ContentRef {
        package: ModId::new("test.native-plugin").unwrap(),
        path: VirtualPath::new("content/plugin.dll").unwrap(),
        size: plugin_bytes.len() as u64,
        digest: Digest::new(Sha256::digest(&plugin_bytes).into()),
    };
    let mut operations = f.plan(None).operations().to_vec();
    operations.push(PatchOperation {
        source_mod: plugin_content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("dlls/Example.DLL").unwrap()),
        action: PatchAction::Replace(plugin_content),
    });
    let companion_content = ContentRef {
        package: ModId::new("test.native-plugin").unwrap(),
        path: VirtualPath::new("content/plugin.cfg").unwrap(),
        size: companion_bytes.len() as u64,
        digest: Digest::new(Sha256::digest(companion_bytes).into()),
    };
    operations.push(PatchOperation {
        source_mod: companion_content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("dlls/config/Example.CFG").unwrap()),
        action: PatchAction::Replace(companion_content),
    });
    let plan = PatchPlan::new(f.id, operations).unwrap();
    let (asset_plan, scripts, plugins) = lua_backend::partition(&plan, KH1_GAME).unwrap();
    assert!(scripts.is_empty());
    assert_eq!(plugins.len(), 2);
    assert_eq!(
        plugins[0].destination,
        ".moogle-panacea/kh1/dll/example.dll"
    );
    assert_eq!(
        plugins[1].destination,
        ".moogle-panacea/kh1/dll/config/example.cfg"
    );

    let reviewed =
        lua_backend::inspect_installation(&f.game, &[], KH1_GAME, false, &plugins, &mut |_| true)
            .unwrap();
    assert!(reviewed.reuses_existing_runtime());
    assert_eq!(reviewed.replacement_files(), ["panacea_settings.txt"]);
    let provider = MapProvider(vec![
        ("content/voice".into(), b"replacement voice".to_vec()),
        ("content/plugin.dll".into(), plugin_bytes.clone()),
        ("content/plugin.cfg".into(), companion_bytes.to_vec()),
    ]);
    let runtime = lua_backend::BackendFiles::prepare_existing(
        &f.game,
        KH1_GAME,
        &[],
        &plugins,
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = f
        .adapter()
        .prepare(&asset_plan, &provider, &f.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let id = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let plugin_path = f.game.join(".moogle-panacea/kh1/dll/example.dll");
    let companion_path = f.game.join(".moogle-panacea/kh1/dll/config/example.cfg");
    assert_eq!(fs::read(&plugin_path).unwrap(), plugin_bytes);
    assert_eq!(fs::read(&companion_path).unwrap(), companion_bytes);
    assert_eq!(fs::read(f.game.join("DBGHELP.dll")).unwrap(), panacea);
    let active_settings = fs::read_to_string(f.game.join("panacea_settings.txt")).unwrap();
    assert!(active_settings.contains(".moogle-panacea"));
    assert!(active_settings.contains("enable_cache=True\r\n"));
    assert!(!f.game.join("LuaBackend.toml").exists());

    let mut installer = FileInstaller::open_existing(&f.game).unwrap().unwrap();
    installer
        .verify_committed(id, &mut |_| InstallControl::Continue)
        .unwrap();
    let journal = installer
        .transactions()
        .unwrap()
        .into_iter()
        .find(|journal| journal.id == id)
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
    assert_eq!(
        lua_backend::inspect_installation(
            &f.game,
            &managed,
            KH1_GAME,
            false,
            &plugins,
            &mut |_| true,
        )
        .unwrap(),
        reviewed
    );
    installer
        .rollback(id, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(installer);
    f.assert_original();
    assert_eq!(
        fs::read(f.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert!(!plugin_path.exists());
    assert!(!companion_path.exists());
    assert_eq!(fs::read(f.game.join("DBGHELP.dll")).unwrap(), panacea);
}

fn assert_loader_restored(f: &Fixture) {
    f.assert_original();
    assert_eq!(
        fs::read(f.game.join("DBGHELP.dll")).unwrap(),
        b"original opaque loader"
    );
    assert_eq!(
        fs::read(f.game.join("LuaBackend.toml")).unwrap(),
        b"original opaque configuration"
    );
    assert_eq!(
        fs::read(f.game.join("scripts/unrelated.lua")).unwrap(),
        b"do not run or change"
    );
    assert!(!f.game.join(lua_backend::SCRIPT_DIR).exists());
}

#[test]
fn loader_backups_survive_reopen_and_profile_switches_without_adopting_our_runtime() {
    let f = Fixture::new();
    let reviewed = existing_loader(&f);
    assert_eq!(
        reviewed.replacement_files(),
        ["DBGHELP.dll", "LuaBackend.toml"]
    );
    for _ in 0..2 {
        let built = prepare_loader(&f, &reviewed);
        let id = built
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .unwrap();
        drop(built);
        let mut installer = FileInstaller::open_existing(&f.game).unwrap().unwrap();
        installer
            .verify_committed(id, &mut |_| InstallControl::Continue)
            .unwrap();
        let journal = installer
            .transactions()
            .unwrap()
            .into_iter()
            .find(|j| j.id == id)
            .unwrap();
        let managed: Vec<_> = journal
            .entries
            .into_iter()
            .map(|e| {
                (
                    e.destination.as_path().to_string_lossy().into_owned(),
                    e.original_digest,
                )
            })
            .collect();
        assert_eq!(
            lua_backend::inspect_installation(&f.game, &managed, KH1_GAME, true, &[], &mut |_| {
                true
            },)
            .unwrap(),
            reviewed
        );
        installer
            .rollback(id, &mut |_| InstallControl::Continue)
            .unwrap();
        drop(installer);
        assert_loader_restored(&f);
    }
}

#[test]
fn loader_replacement_cancellation_and_interruption_restore_originals_and_allow_retry() {
    // Two containers and three runtime files; exercise both sides of every replacement.
    for crash in [false, true] {
        for after in [false, true] {
            for stop in 1..=5 {
                let f = Fixture::new();
                let reviewed = existing_loader(&f);
                let built = prepare_loader(&f, &reviewed);
                let mut seen = 0;
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    built.install(&mut |_| true, &mut |event| {
                        if matches!(
                            (&event, after),
                            (InstallEvent::BeforeReplace(_), false)
                                | (InstallEvent::AfterReplace(_), true)
                        ) {
                            seen += 1;
                            if seen == stop {
                                assert!(!crash, "simulated process interruption");
                                return InstallControl::Cancel;
                            }
                        }
                        InstallControl::Continue
                    })
                }));
                assert!(result.is_err() || result.unwrap().is_err());
                drop(built);
                let mut installer = FileInstaller::open_existing(&f.game).unwrap().unwrap();
                installer
                    .recover(&mut |_| InstallControl::Continue)
                    .unwrap();
                drop(installer);
                assert_loader_restored(&f);
                let retry = prepare_loader(&f, &reviewed);
                let id = retry
                    .install(&mut |_| true, &mut |_| InstallControl::Continue)
                    .unwrap();
                FileInstaller::open_existing(&f.game)
                    .unwrap()
                    .unwrap()
                    .rollback(id, &mut |_| InstallControl::Continue)
                    .unwrap();
                assert_loader_restored(&f);
            }
        }
    }
}

#[test]
fn loader_changed_after_review_or_staging_is_never_overwritten() {
    for after_staging in [false, true] {
        let f = Fixture::new();
        let reviewed = existing_loader(&f);
        let built = after_staging.then(|| prepare_loader(&f, &reviewed));
        fs::write(f.game.join("DBGHELP.dll"), b"changed by another program").unwrap();
        if let Some(built) = built {
            assert!(
                built
                    .install(&mut |_| true, &mut |_| InstallControl::Continue)
                    .is_err()
            );
        } else {
            assert!(
                f.adapter()
                    .prepare(
                        &f.plan(None),
                        &Provider(b"replacement voice"),
                        &f.stage,
                        &mut |_| true
                    )
                    .unwrap()
                    .with_lua_backend(
                        lua_backend::BackendFiles::synthetic(&f.game),
                        &reviewed,
                        &mut |_| true
                    )
                    .is_err()
            );
        }
        assert_eq!(
            fs::read(f.game.join("DBGHELP.dll")).unwrap(),
            b"changed by another program"
        );
        f.assert_original();
    }
}

#[test]
fn unsupported_loader_or_unknown_owned_scripts_are_not_adopted() {
    for name in [
        "DINPUT8.dll",
        "lua54.dll",
        ".moogle-lua-kh1/foreign.lua",
        ".moogle-lua-kh1/profile.lua",
    ] {
        let f = Fixture::new();
        fs::create_dir_all(f.game.join(".moogle-lua-kh1")).unwrap();
        fs::write(f.game.join(name), b"existing content").unwrap();
        assert!(
            lua_backend::inspect_installation(&f.game, &[], KH1_GAME, true, &[], &mut |_| true)
                .is_err()
        );
        assert_eq!(fs::read(f.game.join(name)).unwrap(), b"existing content");
    }
}

#[test]
fn another_loader_appearing_after_staging_blocks_commit() {
    let f = Fixture::new();
    let reviewed = existing_loader(&f);
    let built = prepare_loader(&f, &reviewed);
    fs::write(f.game.join("DINPUT8.dll"), b"another installer").unwrap();
    assert!(
        built
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .is_err()
    );
    assert_loader_restored(&f);
    assert!(FileInstaller::open_existing(&f.game).unwrap().is_none());
}

#[test]
fn all_targets_are_resolved_before_writes_and_no_partial_lua_install_is_allowed() {
    let f = Fixture::new();
    let a = f.adapter();
    for extra in [
        "scripts/mod.lua",
        "dll/mod.dll",
        "missing-base.ard",
        "remastered/missing.ard/voice.bin",
        "remastered/room0.ard/missing.bin",
    ] {
        assert!(
            a.prepare(
                &f.plan(Some(extra)),
                &Provider(b"replacement voice"),
                &f.stage,
                &mut |_| true
            )
            .is_err()
        );
        f.assert_original();
        assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    }
    assert!(!f.game.join(".moogle-workshop-transactions").exists());
}
