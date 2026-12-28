use moogle_domain::{
    AssetTarget, ContentRef, Digest, ModId, PatchAction, PatchOperation, PatchPlan, VirtualPath,
};
use moogle_transaction::{FileInstaller, InstallControl};
use sha2::{Digest as _, Sha256};
use std::fs;

use super::content::MapProvider;
use super::fixture::Fixture;
use crate::games::KH1_GAME;
use crate::lua_backend::fixture::synthetic_amd64_dll;
use crate::lua_backend::{self, BackendFiles, SCRIPT_DIR};

#[test]
fn a_script_and_its_modules_are_installed_and_removed_together() {
    let f = Fixture::new();
    fs::write(
        f.game.join(lua_backend::PANACEA_RUNTIME),
        synthetic_amd64_dll(0x31),
    )
    .unwrap();
    fs::write(f.game.join("LuaBackend.dll"), synthetic_amd64_dll(0x62)).unwrap();
    fs::write(f.game.join("panacea_settings.txt"), b"mod_path=C:\\mods\n").unwrap();
    let dll = synthetic_amd64_dll(0x71);
    let files = [
        ("scripts/start.lua", b"function _OnFrame() end".to_vec()),
        ("scripts/io_packages/Net.dll", dll.clone()),
        ("scripts/io_packages/socket/core.lua", b"return {}".to_vec()),
    ];
    let operations = files.iter().enumerate().map(|(index, (target, bytes))| {
        let content = ContentRef {
            package: ModId::new("test.module").unwrap(),
            path: VirtualPath::new(format!("content/{index}")).unwrap(),
            size: bytes.len() as u64,
            digest: Digest::new(Sha256::digest(bytes).into()),
        };
        PatchOperation {
            source_mod: content.package.clone(),
            target: AssetTarget::Path(VirtualPath::new(*target).unwrap()),
            action: PatchAction::Replace(content),
        }
    });
    let plan = PatchPlan::new(f.id, operations.collect()).unwrap();
    let adapter = f.adapter();
    let parts = adapter
        .split_plan(&plan, true, true, &mut |_| true)
        .unwrap();
    assert!(parts.runs_code() && parts.overlays.is_empty());
    let provider = MapProvider(
        files
            .iter()
            .enumerate()
            .map(|(index, (_, bytes))| (format!("content/{index}"), bytes.clone()))
            .collect(),
    );
    let inspect = |managed: &[_]| {
        let inputs = parts.runtime_inputs();
        lua_backend::inspect_installation(&f.game, managed, KH1_GAME, &inputs, &mut |_| true)
            .unwrap()
    };
    let reviewed = inspect(&[]);
    let prepare = |inputs| {
        BackendFiles::prepare_existing(&f.game, KH1_GAME, inputs, &provider, &mut |_| true).unwrap()
    };
    // Files that nobody reviewed cannot be installed.
    let without_modules = parts.runtime_inputs().with_modules(&[]);
    let build = |files| {
        adapter
            .prepare(&parts.native, &provider, &f.stage, &mut |_| true)
            .unwrap()
            .with_lua_backend(files, &reviewed, &mut |_| true)
    };
    assert!(build(prepare(without_modules)).is_err());
    let id = build(prepare(parts.runtime_inputs()))
        .unwrap()
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let modules = f.game.join(SCRIPT_DIR).join("io_packages");
    assert_eq!(fs::read(modules.join("Net.dll")).unwrap(), dll);
    assert_eq!(
        fs::read(modules.join("socket/core.lua")).unwrap(),
        b"return {}"
    );
    let mut installer = FileInstaller::open_existing(&f.game).unwrap().unwrap();
    installer
        .verify_committed(id, &mut |_| InstallControl::Continue)
        .unwrap();
    let installed = crate::inspect_installed(&installer, &mut |_| InstallControl::Continue);
    let installed = installed.unwrap();
    assert!(installed.intact);
    assert_eq!(inspect(&installed.originals), reviewed);

    installer
        .rollback(id, &mut |_| InstallControl::Continue)
        .unwrap();
    f.assert_original();
    assert!(!f.game.join(SCRIPT_DIR).exists());
    assert!(!f.game.join("LuaBackend.toml").exists());
}
