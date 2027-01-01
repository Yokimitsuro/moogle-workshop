//! Files of `scripts/io_packages`.

use moogle_domain::{InstallationId, PatchOperation, PatchPlan};
use tempfile::TempDir;

use super::{Bytes, plugin_operation, synthetic_dll};
use crate::error::Result;
use crate::games::{BBS_GAME, KH1_GAME};
use crate::lua_backend::backend_files::BackendFiles;
use crate::lua_backend::configuration::dispatcher;
use crate::lua_backend::files::{MODULE_DIR, SCRIPT_DIR, is_managed_install_path};
use crate::lua_backend::fixture::inspect_script;
use crate::lua_backend::inputs::{BackendInputs, MAX_MODULES, MAX_PLUGIN_BYTES, Module};
use crate::lua_backend::partition::partition;

fn plan(operations: Vec<PatchOperation>) -> PatchPlan {
    PatchPlan::new(InstallationId::new(), operations).unwrap()
}

fn module(target: &str, bytes: &[u8]) -> Vec<Module> {
    let plan = plan(vec![plugin_operation(target, "module", bytes)]);
    partition(&plan, BBS_GAME).unwrap().modules
}

#[test]
fn modules_go_next_to_the_scripts_with_their_own_name() {
    let (low, high) = (synthetic_dll(0x41), synthetic_dll(0x42));
    let parts = partition(
        &plan(vec![
            plugin_operation("scripts/start.lua", "script", b"x = 1"),
            plugin_operation("scripts/io_packages/mynet.dll", "low", &low),
            plugin_operation("Scripts/IO_Packages/MyNet.dll", "high", &high),
            plugin_operation("scripts/io_packages/socket/core.dll", "nested", &low),
            plugin_operation("scripts/io_packages/helper.lua", "lua", b"return {}"),
            plugin_operation("scripts/io_packages/LICENSE.txt", "text", b"MIT"),
            plugin_operation("scripts/io_packages/json/settings.json", "data", b"{}"),
            plugin_operation("dlls/plugin.dll", "plugin", &low),
        ]),
        BBS_GAME,
    )
    .unwrap();
    assert!(parts.assets.operations().is_empty());
    assert_eq!((parts.scripts.len(), parts.plugins.len()), (1, 1));
    let found = parts
        .modules
        .iter()
        .map(|module| (module.destination.as_str(), module.content.package.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        found,
        [
            (".moogle-lua-kh1/io_packages/MyNet.dll", "high"),
            (".moogle-lua-kh1/io_packages/socket/core.dll", "nested"),
            (".moogle-lua-kh1/io_packages/helper.lua", "lua"),
            (".moogle-lua-kh1/io_packages/LICENSE.txt", "text"),
            (".moogle-lua-kh1/io_packages/json/settings.json", "data"),
        ]
    );
    for (destination, _) in found {
        assert!(is_managed_install_path(destination), "{destination}");
    }
}

#[test]
fn other_files_and_folders_of_the_scripts_are_rejected() {
    for target in [
        "scripts/io_packages/notes.exe",
        "scripts/io_packages/library",
        "scripts/io_packages/.dll",
        "scripts/io_packages/.hidden/net.dll",
        "scripts/io_load/data.lua",
        "scripts/other/net.dll",
        "scripts/net.dll",
    ] {
        let plan = plan(vec![plugin_operation(target, "bad", b"1")]);
        assert!(partition(&plan, BBS_GAME).is_err(), "{target}");
    }
    for path in [
        MODULE_DIR,
        ".moogle-lua-kh1/io_packages/notes.exe",
        ".moogle-lua-kh1/io_packages/../profile.dll",
        ".moogle-lua-kh1/other/net.dll",
        "io_packages/net.dll",
    ] {
        assert!(!is_managed_install_path(path), "{path}");
    }
}

#[test]
fn the_size_and_the_number_of_modules_are_limited() {
    let sized = |target: &str, size: u64| {
        let mut operation = plugin_operation(target, "module", b"1");
        let moogle_domain::PatchAction::Replace(content) = &mut operation.action else {
            unreachable!()
        };
        content.size = size;
        partition(&plan(vec![operation]), BBS_GAME).is_ok()
    };
    let lua = moogle_lua_runtime::MAX_SOURCE_BYTES as u64;
    for (target, limit) in [
        ("scripts/io_packages/net.dll", MAX_PLUGIN_BYTES),
        ("scripts/io_packages/net.lua", lua),
    ] {
        assert!(sized(target, limit), "{target}");
        assert!(!sized(target, limit + 1), "{target}");
        assert!(!sized(target, 0), "{target}");
    }
    let many = |count: usize| {
        let operations = (0..count).map(|index| {
            plugin_operation(&format!("scripts/io_packages/{index}.dll"), "module", b"1")
        });
        partition(&plan(operations.collect()), BBS_GAME).is_ok()
    };
    assert!(many(MAX_MODULES));
    assert!(!many(MAX_MODULES + 1));
}

#[test]
fn a_module_must_be_what_its_name_says() {
    let folder = TempDir::new().unwrap();
    let prepare = |target: &str, bytes: &[u8]| -> Result<BackendFiles> {
        BackendFiles::prepare_existing(
            folder.path(),
            BBS_GAME,
            BackendInputs::new(&[], &[], &[]).with_modules(&module(target, bytes)),
            &Bytes(bytes.to_vec()),
            &mut |_| true,
        )
    };
    let dll = synthetic_dll(0x41);
    let files = prepare("scripts/io_packages/Net.dll", &dll).unwrap();
    let expected = (format!("{MODULE_DIR}/Net.dll"), dll.clone());
    assert_eq!(files.modules, [expected]);
    // LuaBackend is needed even when a profile only has modules.
    assert!(!files.config.is_empty() && !files.dispatcher.is_empty());
    assert!(prepare("scripts/io_packages/net.lua", b"return {}").is_ok());

    let mut for_32_bits = dll;
    for_32_bits[0x84..0x86].copy_from_slice(&0x014c_u16.to_le_bytes());
    for (target, bytes, reason) in [
        (
            "scripts/io_packages/net.dll",
            &b"text"[..],
            "not a valid PE file",
        ),
        (
            "scripts/io_packages/net.dll",
            &for_32_bits,
            "not an AMD64 Windows DLL",
        ),
        ("scripts/io_packages/net.lua", b"return {", "net.lua"),
        ("scripts/io_packages/net.lua", b"\x1bLuaT", "net.lua"),
    ] {
        let error = prepare(target, bytes).err().expect(reason).to_string();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn only_our_code_is_accepted_in_the_folder_of_the_modules() {
    let folder = TempDir::new().unwrap();
    let modules = folder.path().join(MODULE_DIR);
    std::fs::create_dir_all(modules.join("socket")).unwrap();
    // A module can save its settings there.
    std::fs::write(modules.join("settings.json"), b"{}").unwrap();
    std::fs::write(modules.join("socket/log.txt"), b"log").unwrap();
    assert!(inspect_script(folder.path(), &[], KH1_GAME).is_ok());

    for name in ["net.dll", "socket/Core.DLL", "helper.lua"] {
        let path = modules.join(name);
        std::fs::write(&path, b"code").unwrap();
        assert!(
            inspect_script(folder.path(), &[], KH1_GAME).is_err(),
            "{name}"
        );
        let managed = [(format!("{MODULE_DIR}/{name}"), None)];
        assert!(
            inspect_script(folder.path(), &managed, KH1_GAME).is_ok(),
            "{name}"
        );
        std::fs::remove_file(path).unwrap();
    }
    std::fs::create_dir(folder.path().join(SCRIPT_DIR).join("other")).unwrap();
    assert!(inspect_script(folder.path(), &[], KH1_GAME).is_err());
}

#[test]
fn a_script_of_the_profile_can_load_a_module() {
    let folder = TempDir::new().unwrap();
    let modules = folder.path().join("io_packages");
    std::fs::create_dir(&modules).unwrap();
    std::fs::write(modules.join("Helper.lua"), b"return { value = 7 }").unwrap();
    let lua = mlua::Lua::new();
    // LuaBackend sets the path like this before it runs a script.
    let search = modules.join("?.lua").to_string_lossy().into_owned();
    lua.globals()
        .get::<mlua::Table>("package")
        .unwrap()
        .set("path", search)
        .unwrap();
    lua.load("function ConsolePrint(text) error(text) end")
        .exec()
        .unwrap();
    let source = "function _OnInit() found(require('Helper').value) end";
    lua.load("result = 0; function found(value) result = value end")
        .exec()
        .unwrap();
    lua.load(dispatcher(&[("start.lua".into(), source.into())]))
        .exec()
        .unwrap();
    lua.load("_OnInit(); assert(result == 7)").exec().unwrap();
}
