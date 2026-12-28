//! Decides what must be installed or reviewed for a profile.

use moogle_adapter_api::Observer;
use moogle_domain::Digest;
use std::path::Path;

use super::configuration::supported_game;
use super::files::{
    OWNED_FILES, PANACEA_LUA_BACKEND, PANACEA_RUNTIME, PANACEA_SETTINGS, SCRIPT_DIR,
};
use super::inputs::Plugin;
use super::loader::{LoaderState, RuntimeState, inspect_managed_panacea_tree, runtime_state};
use super::overlays::Overlay;
use crate::error::{Error, Result};
use crate::io;

/// Only looks at what is installed. Unknown loaders and native files are rejected.
/// `managed` must come from a verified transaction, never from the interface.
pub fn inspect_installation(
    root: &Path,
    managed: &[(String, Option<Digest>)],
    game: &str,
    needs_lua: bool,
    plugins: &[Plugin],
    observer: &mut Observer<'_>,
) -> Result<LoaderState> {
    inspect_installation_with_overlays(root, managed, game, needs_lua, plugins, &[], observer)
}

pub fn inspect_installation_with_overlays(
    root: &Path,
    managed: &[(String, Option<Digest>)],
    game: &str,
    needs_lua: bool,
    plugins: &[Plugin],
    overlays: &[Overlay],
    observer: &mut Observer<'_>,
) -> Result<LoaderState> {
    let plugin_destinations = plugins
        .iter()
        .map(|plugin| plugin.destination.clone())
        .collect::<Vec<_>>();
    let overlay_destinations = overlays
        .iter()
        .map(|overlay| overlay.destination.clone())
        .collect::<Vec<_>>();
    inspect_requirements(
        root,
        managed,
        game,
        needs_lua,
        &plugin_destinations,
        &overlay_destinations,
        observer,
    )
}

pub(super) fn inspect_requirements(
    root: &Path,
    managed: &[(String, Option<Digest>)],
    game: &str,
    needs_lua: bool,
    plugin_destinations: &[String],
    overlay_destinations: &[String],
    observer: &mut Observer<'_>,
) -> Result<LoaderState> {
    let root = io::root(root)?;
    let game = supported_game(game)?;
    let owned = |name: &str| {
        managed
            .iter()
            .find(|(p, _)| p.replace('\\', "/").eq_ignore_ascii_case(name))
    };
    for name in ["DINPUT8.dll", "lua54.dll"] {
        match std::fs::symlink_metadata(root.join(name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
            Ok(_) => {
                io::file(&root, Path::new(name))?;
                return Err(Error::Runtime(format!(
                    "Another loader is present: {name}. Automatic replacement supports DBGHELP.dll and LuaBackend.toml only. Remove this other loader with its original installer first."
                )));
            }
        }
    }
    inspect_managed_panacea_tree(&root, managed)?;
    let managed_panacea = owned(PANACEA_RUNTIME).is_some();
    let settings_identity = match owned(PANACEA_SETTINGS) {
        Some((_, Some(digest))) => Some(*digest),
        Some((_, None)) if managed_panacea => None,
        Some((_, None)) => {
            return Err(Error::Invalid(
                "managed Panacea settings have no recoverable original",
            ));
        }
        None => None,
    };
    let runtime = runtime_state(
        &root,
        needs_lua,
        !plugin_destinations.is_empty() || !overlay_destinations.is_empty(),
        managed_panacea,
        settings_identity,
        observer,
    )?;
    let directory = root.join(SCRIPT_DIR);
    match std::fs::symlink_metadata(&directory) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
        Ok(_) => {
            io::root(&directory)?;
            for entry in std::fs::read_dir(&directory)? {
                let entry = entry?;
                let relative = format!("{SCRIPT_DIR}/{}", entry.file_name().to_string_lossy());
                io::file(&root, Path::new(&relative))?;
                if !OWNED_FILES.contains(&relative.as_str()) || owned(&relative).is_none() {
                    return Err(Error::Invalid(
                        "unmanaged files in the profile script directory",
                    ));
                }
            }
        }
    }
    let mut originals = Vec::new();
    let mut owned_runtime_files = Vec::new();
    if matches!(runtime, RuntimeState::PanaceaRequired)
        || matches!(runtime, RuntimeState::ExistingPanacea { managed: true, .. })
    {
        owned_runtime_files.extend(moogle_external_tools::panacea::destinations());
        if needs_lua {
            owned_runtime_files.push(PANACEA_LUA_BACKEND);
        }
    }
    if needs_lua {
        if matches!(&runtime, RuntimeState::ExistingPanacea { .. }) {
            owned_runtime_files.push("LuaBackend.toml");
        } else if !matches!(&runtime, RuntimeState::PanaceaRequired) {
            owned_runtime_files.extend(["DBGHELP.dll", "LuaBackend.toml"]);
        } else {
            owned_runtime_files.push("LuaBackend.toml");
        }
    }
    if !plugin_destinations.is_empty() || !overlay_destinations.is_empty() {
        owned_runtime_files.push(PANACEA_SETTINGS);
    }
    for name in owned_runtime_files {
        let digest = if let Some((_, original)) = owned(name) {
            *original
        } else {
            match std::fs::symlink_metadata(root.join(name)) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(e.into()),
                Ok(meta) => {
                    if meta.len() > 64 * 1024 * 1024 {
                        return Err(Error::Invalid("existing loader exceeds backup size limit"));
                    }
                    Some(io::hash(&io::file(&root, Path::new(name))?, observer)?)
                }
            }
        };
        originals.push((name.to_owned(), digest));
    }
    let mut selected_plugins = Vec::new();
    for destination in plugin_destinations {
        let destination = destination.clone();
        let digest = if let Some((_, original)) = owned(&destination) {
            *original
        } else {
            match std::fs::symlink_metadata(root.join(&destination)) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
                Ok(_) => {
                    return Err(Error::Runtime(format!(
                        "An unmanaged native plugin already exists: {destination}. Move it outside the manager-owned directory before playing."
                    )));
                }
            }
        };
        originals.push((destination.clone(), digest));
        selected_plugins.push(destination);
    }
    let mut selected_overlays = Vec::new();
    for destination in overlay_destinations {
        let destination = destination.clone();
        let digest = if let Some((_, original)) = owned(&destination) {
            *original
        } else {
            match std::fs::symlink_metadata(root.join(&destination)) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
                Ok(_) => {
                    return Err(Error::Runtime(format!(
                        "An unmanaged data overlay already exists: {destination}. Move it outside the manager-owned directory before playing."
                    )));
                }
            }
        };
        originals.push((destination.clone(), digest));
        selected_overlays.push(destination);
    }
    Ok(LoaderState {
        originals,
        runtime,
        game,
        needs_lua,
        plugins: selected_plugins,
        overlays: selected_overlays,
    })
}
