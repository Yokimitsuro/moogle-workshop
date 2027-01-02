mod modules;

use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_domain::{
    AssetTarget, ContentRef, Digest, InstallationId, ModId, PatchAction, PatchOperation, PatchPlan,
    VirtualPath,
};
use sha2::{Digest as _, Sha256};
use std::io::Write;
use std::path::Path;
use tempfile::TempDir;

use super::backend_files::BackendFiles;
use super::configuration::{configuration, dispatcher, literal};
use super::files::decode_archive;
use super::files::{
    LUA_RUNTIME, PANACEA_LUA_BACKEND, PANACEA_RUNTIME, PANACEA_SETTINGS, path_for_game,
};
use super::fixture::inspect_script;
use super::inputs::BackendInputs;
use super::inspect::inspect_installation;
use super::partition::{Partition, partition};
use super::plugin_file::PluginFile;
use crate::games::{BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME};

fn operation(path: &str, name: &str) -> PatchOperation {
    let package = ModId::new(name).unwrap();
    PatchOperation {
        source_mod: package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Replace(ContentRef {
            package,
            path: VirtualPath::new("content/script.lua").unwrap(),
            size: 1,
            digest: Digest::new([0; 32]),
        }),
    }
}

fn plugin_operation(path: &str, name: &str, bytes: &[u8]) -> PatchOperation {
    let package = ModId::new(name).unwrap();
    PatchOperation {
        source_mod: package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Replace(ContentRef {
            package,
            path: VirtualPath::new(format!("content/{name}.dll")).unwrap(),
            size: bytes.len() as u64,
            digest: Digest::new(Sha256::digest(bytes).into()),
        }),
    }
}

struct Bytes(Vec<u8>);

impl ContentProvider for Bytes {
    fn copy_to(
        &self,
        _: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        writer.write_all(&self.0)?;
        Ok(())
    }
}

fn synthetic_dll(marker: u8) -> Vec<u8> {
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

fn write_existing_runtime(root: &Path) {
    std::fs::write(root.join(PANACEA_RUNTIME), synthetic_dll(0x31)).unwrap();
    std::fs::write(root.join(PANACEA_LUA_BACKEND), synthetic_dll(0x62)).unwrap();
    std::fs::write(
        root.join(PANACEA_SETTINGS),
        "mod_path=C:\\mods\n\nenable_cache=True\n",
    )
    .unwrap();
}

fn write_panacea(root: &Path) {
    std::fs::write(root.join(PANACEA_RUNTIME), synthetic_dll(0x31)).unwrap();
    std::fs::write(
        root.join(PANACEA_SETTINGS),
        "mod_path=C:\\mods\n\nenable_cache=True\n",
    )
    .unwrap();
}

#[test]
fn partition_keeps_highest_priority_duplicate_and_does_not_drop_assets() {
    let plan = PatchPlan::new(
        InstallationId::new(),
        vec![
            operation("scripts/shared.lua", "low"),
            operation("remastered/a/b", "asset"),
            operation("scripts/another.lua", "middle"),
            operation("scripts/SHARED.lua", "high"),
        ],
    )
    .unwrap();
    let Partition {
        assets,
        scripts,
        plugins,
        ..
    } = partition(&plan, KH1_GAME).unwrap();
    assert_eq!(assets.operations().len(), 1);
    assert!(plugins.is_empty());
    assert_eq!(
        scripts
            .iter()
            .map(|s| s.content.package.as_str())
            .collect::<Vec<_>>(),
        vec!["middle", "high"]
    );
    for path in ["scripts/data.bin", "scripts/nested/file.lua"] {
        let plan = PatchPlan::new(InstallationId::new(), vec![operation(path, "bad")]).unwrap();
        assert!(partition(&plan, KH1_GAME).is_err());
    }
}

#[test]
fn partition_preserves_conditional_asset_targets() {
    let plan = PatchPlan::new_with_optional_targets(
        InstallationId::new(),
        vec![
            operation("missing/conditional.bin", "asset"),
            operation("scripts/profile.lua", "script"),
        ],
        vec![0],
    )
    .unwrap();
    let Partition {
        assets,
        scripts,
        plugins,
        ..
    } = partition(&plan, KH1_GAME).unwrap();
    assert_eq!(assets.operations().len(), 1);
    assert!(assets.target_is_optional(0));
    assert_eq!(scripts.len(), 1);
    assert!(plugins.is_empty());
}

#[test]
fn partition_normalizes_native_plugin_aliases_and_keeps_the_highest_priority() {
    let low = synthetic_dll(0x41);
    let high = synthetic_dll(0x42);
    let plan = PatchPlan::new(
        InstallationId::new(),
        vec![
            plugin_operation("dlls/Shared.DLL", "low-plugin", &low),
            plugin_operation("dll/shared.dll", "high-plugin", &high),
        ],
    )
    .unwrap();
    let Partition {
        assets,
        scripts,
        plugins,
        ..
    } = partition(&plan, KH2_GAME).unwrap();
    assert!(assets.operations().is_empty());
    assert!(scripts.is_empty());
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0].content.package.as_str(), "high-plugin");
    assert_eq!(plugins[0].destination, ".moogle-panacea/kh2/dll/shared.dll");
    let nested = PatchPlan::new(
        InstallationId::new(),
        vec![plugin_operation(
            "dlls/modules/plugin.dll",
            "nested-plugin",
            &low,
        )],
    )
    .unwrap();
    let nested_plugins = partition(&nested, KH1_GAME).unwrap().plugins;
    assert_eq!(
        nested_plugins[0].destination,
        ".moogle-panacea/kh1/dll/modules/plugin.dll"
    );

    for target in ["dll/setup.exe", "dlls/.dll", "dll/.hidden/a.bin"] {
        let plan = PatchPlan::new(
            InstallationId::new(),
            vec![plugin_operation(target, "bad-plugin", &low)],
        )
        .unwrap();
        assert!(partition(&plan, KH1_GAME).is_err());
    }
}

#[test]
fn what_a_plugin_reads_is_not_code() {
    let plan = PatchPlan::new(
        InstallationId::new(),
        vec![
            plugin_operation("dll/example.dll", "plugin", &synthetic_dll(0x41)),
            plugin_operation("dlls/Tweaks/Offsets.BIN", "plugin", b"offsets"),
            plugin_operation("dll/looks/without-ending", "plugin", b"picture"),
        ],
    )
    .unwrap();
    let Partition {
        assets, plugins, ..
    } = partition(&plan, KH2_GAME).unwrap();
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0].kind, PluginFile::Code);
    let targets: Vec<_> = assets.operations().iter().map(|it| &it.target).collect();
    let target = |path: &str| AssetTarget::Path(VirtualPath::new(path).unwrap());
    assert_eq!(
        targets,
        [
            &target("dll/tweaks/offsets.bin"),
            &target("dll/looks/without-ending")
        ]
    );
}

#[test]
fn partition_accepts_bounded_plugin_companion_files() {
    let config = b"enabled=true\n";
    let plan = PatchPlan::new(
        InstallationId::new(),
        vec![plugin_operation("dll/Plugin.CFG", "plugin-config", config)],
    )
    .unwrap();
    let Partition {
        assets,
        scripts,
        plugins,
        ..
    } = partition(&plan, KH2_GAME).unwrap();
    assert!(assets.operations().is_empty());
    assert!(scripts.is_empty());
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0].kind, PluginFile::Settings);
    assert_eq!(plugins[0].destination, ".moogle-panacea/kh2/dll/plugin.cfg");

    let prepared = BackendFiles::prepare_existing(
        tempfile::tempdir().unwrap().path(),
        KH2_GAME,
        BackendInputs::new(&[], &plugins, &[]),
        &Bytes(config.to_vec()),
        &mut |_| true,
    )
    .unwrap();
    assert_eq!(
        prepared.plugins,
        vec![(".moogle-panacea/kh2/dll/plugin.cfg".into(), config.to_vec())]
    );
}

#[test]
fn native_plugins_request_panacea_but_not_lua_backend() {
    let bytes = synthetic_dll(0x72);
    let plan = PatchPlan::new(
        InstallationId::new(),
        vec![plugin_operation("dlls/plugin.dll", "plugin", &bytes)],
    )
    .unwrap();
    let plugins = partition(&plan, KH1_GAME).unwrap().plugins;
    let clean = TempDir::new().unwrap();
    let clean_review = inspect_installation(
        clean.path(),
        &[],
        KH1_GAME,
        &BackendInputs::new(&[], &plugins, &[]),
        &mut |_| true,
    )
    .unwrap();
    assert!(clean_review.requires_panacea_install());
    assert!(!clean_review.reuses_existing_runtime());
    assert!(clean_review.replacement_files().is_empty());

    let installed = TempDir::new().unwrap();
    write_panacea(installed.path());
    let reviewed = inspect_installation(
        installed.path(),
        &[],
        KH1_GAME,
        &BackendInputs::new(&[], &plugins, &[]),
        &mut |_| true,
    )
    .unwrap();
    assert!(reviewed.reuses_existing_runtime());
    assert_eq!(reviewed.replacement_files(), [PANACEA_SETTINGS]);
    assert!(
        inspect_script(installed.path(), &[], KH1_GAME)
            .unwrap_err()
            .to_string()
            .contains("has no LuaBackend.dll")
    );
}

#[test]
fn native_plugin_payload_must_be_the_reviewed_amd64_dll() {
    let dir = TempDir::new().unwrap();
    write_panacea(dir.path());
    let valid = synthetic_dll(0x72);
    let plan = PatchPlan::new(
        InstallationId::new(),
        vec![plugin_operation("dlls/plugin.dll", "plugin", &valid)],
    )
    .unwrap();
    let plugins = partition(&plan, KH1_GAME).unwrap().plugins;
    assert!(
        BackendFiles::prepare_existing(
            dir.path(),
            KH1_GAME,
            BackendInputs::new(&[], &plugins, &[]),
            &Bytes(b"not a DLL".to_vec()),
            &mut |_| true
        )
        .is_err()
    );
    let mut wrong_arch = valid.clone();
    wrong_arch[0x84..0x86].copy_from_slice(&0x014c_u16.to_le_bytes());
    let wrong_plan = PatchPlan::new(
        InstallationId::new(),
        vec![plugin_operation("dlls/plugin.dll", "plugin", &wrong_arch)],
    )
    .unwrap();
    let wrong_plugins = partition(&wrong_plan, KH1_GAME).unwrap().plugins;
    assert!(
        BackendFiles::prepare_existing(
            dir.path(),
            KH1_GAME,
            BackendInputs::new(&[], &wrong_plugins, &[]),
            &Bytes(wrong_arch),
            &mut |_| true
        )
        .err()
        .unwrap()
        .to_string()
        .contains("not an AMD64 Windows DLL")
    );
}

#[test]
fn unmanaged_files_in_the_reserved_plugin_tree_fail_closed() {
    let dir = TempDir::new().unwrap();
    write_panacea(dir.path());
    std::fs::create_dir_all(dir.path().join(".moogle-panacea/kh1/dll")).unwrap();
    std::fs::write(
        dir.path().join(".moogle-panacea/kh1/dll/foreign.dll"),
        synthetic_dll(0x50),
    )
    .unwrap();
    let bytes = synthetic_dll(0x72);
    let plan = PatchPlan::new(
        InstallationId::new(),
        vec![plugin_operation("dlls/plugin.dll", "plugin", &bytes)],
    )
    .unwrap();
    let plugins = partition(&plan, KH1_GAME).unwrap().plugins;
    assert!(
        inspect_installation(
            dir.path(),
            &[],
            KH1_GAME,
            &BackendInputs::new(&[], &plugins, &[]),
            &mut |_| { true }
        )
        .is_err()
    );
    assert!(
        dir.path()
            .join(".moogle-panacea/kh1/dll/foreign.dll")
            .exists()
    );
}

#[test]
fn ambiguous_panacea_mod_path_is_rejected_before_plugin_consent() {
    let dir = TempDir::new().unwrap();
    write_panacea(dir.path());
    std::fs::write(
        dir.path().join(PANACEA_SETTINGS),
        "mod_path=C:\\first\nmod_path=C:\\second\n",
    )
    .unwrap();
    let bytes = synthetic_dll(0x72);
    let plan = PatchPlan::new(
        InstallationId::new(),
        vec![plugin_operation("dlls/plugin.dll", "plugin", &bytes)],
    )
    .unwrap();
    let plugins = partition(&plan, KH1_GAME).unwrap().plugins;
    assert!(
        inspect_installation(
            dir.path(),
            &[],
            KH1_GAME,
            &BackendInputs::new(&[], &plugins, &[]),
            &mut |_| { true }
        )
        .unwrap_err()
        .to_string()
        .contains("exactly one mod_path")
    );
}

#[test]
fn proton_receives_the_folders_from_the_root_of_the_disk() {
    for (folder, expected) in [
        ("/home/deck/KH 2.8/mods", r"Z:\home\deck\KH 2.8\mods"),
        (r"\\?\C:\KH\mods", r"C:\KH\mods"),
        (r"D:\KH\mods", r"D:\KH\mods"),
    ] {
        assert_eq!(path_for_game(Path::new(folder)).unwrap(), expected);
    }
    assert!(path_for_game(Path::new("/home/deck/a\nb")).is_err());
    assert!(path_for_game(Path::new("/home/deck/a\\b")).is_err());
}

#[test]
fn dispatcher_isolates_globals_and_runs_high_priority_last_without_callback_recursion() {
    let lua = mlua::Lua::new();
    lua.load("events = {}; function Record(value) events[#events+1] = value end")
        .exec()
        .unwrap();
    let code = dispatcher(&[
("low.lua".into(), "value='low'; function _OnInit() Record(value..'-init') end; function _OnFrame() Record(value) end".into()),
("no-callback.lua".into(), "value='isolated'".into()),
("high.lua".into(), "value='high'; function _OnInit() Record(value..'-init') end; function _OnFrame() Record(value) end".into()),
]);
    lua.load(code).exec().unwrap();
    lua.load("_OnInit(); _OnFrame(); assert(value == nil); assert(table.concat(events, ',') == 'low-init,high-init,low,high')").exec().unwrap();
}

#[test]
fn callback_error_stops_all_subsequent_profile_callbacks() {
    let lua = mlua::Lua::new();
    lua.load("calls=0; logs=0; function ConsolePrint() logs=logs+1 end; function Record() calls=calls+1 end").exec().unwrap();
    lua.load(dispatcher(&[
        (
            "broken.lua".into(),
            "function _OnFrame() error('synthetic failure') end".into(),
        ),
        (
            "later.lua".into(),
            "function _OnFrame() Record() end".into(),
        ),
    ]))
    .exec()
    .unwrap();
    lua.load("_OnInit(); _OnFrame(); _OnFrame(); assert(calls == 0); assert(logs == 1)")
        .exec()
        .unwrap();
}

#[test]
fn native_archive_must_match_the_pinned_release() {
    assert!(decode_archive(b"MZ fake runtime").is_err());
}

#[test]
fn lua_literal_cannot_be_terminated_by_source() {
    assert_eq!(literal("a]]b]=]c"), "[==[\na]]b]=]c]==]");
}

#[test]
fn configuration_is_owned_and_loads_only_the_selected_game() {
    let dir = TempDir::new().unwrap();
    for (game, selected) in [
        (KH1_GAME, "kh1"),
        (RECOM_GAME, "recom"),
        (KH2_GAME, "kh2"),
        (BBS_GAME, "bbs"),
        (DDD_GAME, "kh3d"),
    ] {
        let parsed: toml::Table =
            toml::from_str(&configuration(dir.path(), game).unwrap()).unwrap();
        assert_eq!(
            parsed[selected]["scripts"][0]["relative"].as_bool(),
            Some(false)
        );
        for key in ["kh1", "kh2", "recom", "bbs", "kh3d"] {
            if key != selected {
                assert!(parsed[key]["scripts"].as_array().unwrap().is_empty());
            }
        }
    }
    assert!(configuration(dir.path(), "unknown-game").is_err());
}

#[test]
fn unmanaged_loader_is_reviewed_without_modifying_it() {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join(LUA_RUNTIME), b"another loader").unwrap();
    let reviewed = inspect_script(dir.path(), &[], KH1_GAME).unwrap();
    assert_eq!(reviewed.replacement_files(), vec![LUA_RUNTIME]);
    assert_eq!(
        std::fs::read(dir.path().join(LUA_RUNTIME)).unwrap(),
        b"another loader"
    );
}

#[test]
fn existing_panacea_and_lua_backend_are_hashed_for_reuse() {
    let dir = TempDir::new().unwrap();
    write_existing_runtime(dir.path());
    std::fs::write(dir.path().join("LuaBackend.toml"), b"previous config").unwrap();
    let first = inspect_script(dir.path(), &[], KH1_GAME).unwrap();
    assert!(first.reuses_existing_runtime());
    assert_eq!(first.runtime_identity().len(), 3);
    assert_eq!(first.replacement_files(), ["LuaBackend.toml"]);
    std::fs::write(
        dir.path().join(PANACEA_SETTINGS),
        "mod_path=C:\\different-mods\n",
    )
    .unwrap();
    let second = inspect_script(dir.path(), &[], KH1_GAME).unwrap();
    assert_ne!(first, second);
}

#[test]
fn partial_or_malformed_existing_runtime_fails_closed() {
    for name in [PANACEA_SETTINGS, PANACEA_LUA_BACKEND] {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join(name), b"present").unwrap();
        assert!(inspect_script(dir.path(), &[], KH1_GAME).is_err());
    }
    let dir = TempDir::new().unwrap();
    write_existing_runtime(dir.path());
    std::fs::write(dir.path().join(PANACEA_SETTINGS), b"enable_cache=True\n").unwrap();
    assert!(inspect_script(dir.path(), &[], KH1_GAME).is_err());
}
