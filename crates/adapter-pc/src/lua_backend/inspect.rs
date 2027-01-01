//! Decides what must be installed or reviewed for a profile.

use moogle_adapter_api::Observer;
use moogle_domain::Digest;
use std::path::Path;

use super::configuration::supported_game;
use super::files::{
    LUA_BACKEND_SETTINGS, LUA_RUNTIME, MODULE_DIR, OTHER_LOADER, OWNED_FILES, PANACEA_LUA_BACKEND,
    PANACEA_RUNTIME, PANACEA_SETTINGS, SCRIPT_DIR, is_module_path,
};
use super::inputs::BackendInputs;
use super::loader::{
    LoaderState, RuntimeState, inspect_managed_panacea_tree, present, runtime_state,
};
use crate::error::{Error, Result};
use crate::io;

const MAX_BACKUP: u64 = 64 * 1024 * 1024;
const MAX_SCRIPT_FOLDER_ENTRIES: usize = 4_096;

/// Looks at what is installed. Loaders and native files that it does not know are an error.
/// `managed` has to come from a verified transaction, never from the interface.
pub fn inspect_installation(
    root: &Path,
    managed: &[(String, Option<Digest>)],
    game: &str,
    inputs: &BackendInputs<'_>,
    observer: &mut Observer<'_>,
) -> Result<LoaderState> {
    let needs = Needs {
        game: supported_game(game)?,
        lua: inputs.needs_lua(),
        modules: inputs
            .modules
            .iter()
            .map(|module| module.destination.clone())
            .collect(),
        plugins: inputs
            .plugins
            .iter()
            .map(|plugin| plugin.destination.clone())
            .collect(),
        overlays: inputs
            .overlays
            .iter()
            .map(|overlay| overlay.destination.clone())
            .collect(),
    };
    inspect_requirements(root, managed, needs, observer)
}

/// What a profile uses. The files are the ones that will be installed.
pub(super) struct Needs {
    pub(super) game: &'static str,
    pub(super) lua: bool,
    pub(super) modules: Vec<String>,
    pub(super) plugins: Vec<String>,
    pub(super) overlays: Vec<String>,
}

pub(super) fn inspect_requirements(
    root: &Path,
    managed: &[(String, Option<Digest>)],
    needs: Needs,
    observer: &mut Observer<'_>,
) -> Result<LoaderState> {
    let root = io::root(root)?;
    let managed = Managed(managed);
    reject_other_loader(&root)?;
    inspect_managed_panacea_tree(&root, managed.0)?;
    let uses_panacea = !needs.plugins.is_empty() || !needs.overlays.is_empty();
    let runtime = runtime_state(
        &root,
        needs.lua,
        uses_panacea,
        managed.original(PANACEA_RUNTIME).is_some(),
        managed.original_settings()?,
        observer,
    )?;
    check_script_folder(&root, &managed)?;

    let mut originals = Vec::new();
    for name in runtime_files(&runtime, needs.lua, uses_panacea) {
        let original = match managed.original(name) {
            Some(original) => original,
            None => existing_file(&root, name, observer)?,
        };
        originals.push((name.to_owned(), original));
    }
    let modules = needs.modules.iter().map(|name| ("Lua module", name));
    let plugins = needs.plugins.iter().map(|name| ("native plugin", name));
    let overlays = needs.overlays.iter().map(|name| ("data overlay", name));
    for (kind, name) in modules.chain(plugins).chain(overlays) {
        let original = match managed.original(name) {
            Some(original) => original,
            None if present(&root, name)? => {
                return Err(Error::Runtime(format!(
                    "An unmanaged {kind} already exists: {name}. Move it outside the manager-owned directory before playing."
                )));
            }
            None => None,
        };
        originals.push((name.clone(), original));
    }
    Ok(LoaderState {
        originals,
        runtime,
        game: needs.game,
        needs_lua: needs.lua,
        modules: needs.modules,
        plugins: needs.plugins,
        overlays: needs.overlays,
    })
}

/// The files that we installed, with the digest of the ones that they replaced.
struct Managed<'a>(&'a [(String, Option<Digest>)]);

impl Managed<'_> {
    /// `None` when the file is not ours.
    fn original(&self, name: &str) -> Option<Option<Digest>> {
        self.0
            .iter()
            .find(|(path, _)| path.replace('\\', "/").eq_ignore_ascii_case(name))
            .map(|(_, original)| *original)
    }

    /// Settings of a Panacea that is not ours always replaced the ones of the player.
    fn original_settings(&self) -> Result<Option<Digest>> {
        match self.original(PANACEA_SETTINGS) {
            Some(None) if self.original(PANACEA_RUNTIME).is_none() => Err(Error::Invalid(
                "managed Panacea settings have no recoverable original",
            )),
            original => Ok(original.flatten()),
        }
    }
}

fn reject_other_loader(root: &Path) -> Result<()> {
    if !present(root, OTHER_LOADER)? {
        return Ok(());
    }
    io::file(root, Path::new(OTHER_LOADER))?;
    Err(Error::Runtime(format!(
        "Another loader is present: {OTHER_LOADER}. Automatic replacement supports {LUA_RUNTIME} and LuaBackend.toml only. Remove this other loader with its original installer first."
    )))
}

/// LuaBackend runs every script in this folder, so it can only have ours. The modules can
/// leave their own data next to them.
fn check_script_folder(root: &Path, managed: &Managed<'_>) -> Result<()> {
    if !present(root, SCRIPT_DIR)? {
        return Ok(());
    }
    let mut folders = vec![SCRIPT_DIR.to_owned()];
    let mut entries = 0;
    while let Some(folder) = folders.pop() {
        let path = root.join(&folder);
        io::root(&path)?;
        for entry in std::fs::read_dir(&path)? {
            let entry = entry?;
            entries += 1;
            if entries > MAX_SCRIPT_FOLDER_ENTRIES {
                return Err(Error::Invalid("profile script directory entry limit"));
            }
            let name = format!("{folder}/{}", entry.file_name().to_string_lossy());
            let in_modules = format!("{name}/").starts_with(&format!("{MODULE_DIR}/"));
            if in_modules && entry.file_type()?.is_dir() {
                folders.push(name);
                continue;
            }
            io::file(root, Path::new(&name))?;
            let is_data = [".txt", ".json"]
                .iter()
                .any(|extension| name.to_ascii_lowercase().ends_with(extension));
            let is_code = !in_modules || (is_module_path(&name) && !is_data);
            let is_ours = (OWNED_FILES.contains(&name.as_str()) || is_module_path(&name))
                && managed.original(&name).is_some();
            if is_code && !is_ours {
                return Err(Error::Invalid(
                    "unmanaged files in the profile script directory",
                ));
            }
        }
    }
    Ok(())
}

/// The files of Panacea and LuaBackend that have to be written.
fn runtime_files(runtime: &RuntimeState, needs_lua: bool, uses_panacea: bool) -> Vec<&'static str> {
    let mut files = Vec::new();
    if matches!(
        runtime,
        RuntimeState::PanaceaRequired | RuntimeState::ExistingPanacea { managed: true, .. }
    ) {
        files.extend(moogle_external_tools::panacea::destinations());
        if needs_lua {
            files.push(PANACEA_LUA_BACKEND);
        }
    }
    if needs_lua {
        if !matches!(
            runtime,
            RuntimeState::PanaceaRequired | RuntimeState::ExistingPanacea { .. }
        ) {
            files.push(LUA_RUNTIME);
        }
        files.push(LUA_BACKEND_SETTINGS);
    }
    if uses_panacea {
        files.push(PANACEA_SETTINGS);
    }
    files
}

/// The digest of a file of the player that is going to be replaced.
fn existing_file(root: &Path, name: &str, observer: &mut Observer<'_>) -> Result<Option<Digest>> {
    if !present(root, name)? {
        return Ok(None);
    }
    if std::fs::symlink_metadata(root.join(name))?.len() > MAX_BACKUP {
        return Err(Error::Invalid("existing loader exceeds backup size limit"));
    }
    Ok(Some(io::hash(&io::file(root, Path::new(name))?, observer)?))
}
