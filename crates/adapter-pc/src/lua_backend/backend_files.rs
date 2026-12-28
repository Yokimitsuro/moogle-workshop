//! The files of Panacea and LuaBackend that will be installed.

use moogle_adapter_api::{ContentProvider, Observer};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use super::configuration::{configuration, dispatcher, supported_game};
use super::files::{PANACEA_LUA_BACKEND, decode_archive};
use super::inputs::{BackendInputs, MAX_MODULES, MAX_PLUGINS, MAX_SCRIPTS};
use super::overlays::{MAX_OVERLAYS, PreparedOverlay, prepare_overlays};
use super::profile_cache;
use super::sources::{prepare_modules, prepare_plugins, read_scripts};
use crate::error::{Error, Result};

/// Only this module can fill it, so other code cannot add native files.
pub struct BackendFiles {
    pub(super) game: &'static str,
    pub(super) dll: Option<Vec<u8>>,
    pub(super) panacea: Vec<(String, Vec<u8>)>,
    pub(super) config: Vec<u8>,
    pub(super) dispatcher: Vec<u8>,
    pub(super) modules: Vec<(String, Vec<u8>)>,
    pub(super) plugins: Vec<(String, Vec<u8>)>,
    pub(super) overlays: Vec<PreparedOverlay>,
    /// Where the plugins and the loose files go. They can also be in the cache.
    pub(super) plugin_destinations: Vec<String>,
    pub(super) overlay_destinations: Vec<String>,
    /// The folder in the cache, when the files are not copied to the game.
    pub(super) profile_data: Option<PathBuf>,
    /// The temporary folder of `overlays`.
    pub(super) workspace: Option<TempDir>,
}

impl BackendFiles {
    /// Installs LuaBackend alone, which can only load scripts.
    pub fn prepare(
        archive: &[u8],
        root: &Path,
        game: &str,
        inputs: BackendInputs<'_>,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let dll = decode_archive(archive)?;
        if !inputs.plugins.is_empty() || !inputs.overlays.is_empty() {
            return Err(Error::Runtime(
                "Panacea data overlays and native plugins require an existing Panacea installation; the standalone LuaBackend runtime cannot load them."
                    .into(),
            ));
        }
        Self::prepare_sources(Some(dll), Vec::new(), root, game, inputs, content, observer)
    }

    /// Uses the runtime that the player already has.
    pub fn prepare_existing(
        root: &Path,
        game: &str,
        inputs: BackendInputs<'_>,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Self::prepare_sources(None, Vec::new(), root, game, inputs, content, observer)
    }

    /// Installs Panacea, and also LuaBackend if there are scripts.
    pub fn prepare_managed_panacea(
        payload: moogle_external_tools::panacea::WindowsPayload,
        lua_archive: Option<&[u8]>,
        root: &Path,
        game: &str,
        inputs: BackendInputs<'_>,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let mut panacea = payload
            .files()
            .map(|(destination, bytes)| (destination.to_owned(), bytes.to_vec()))
            .collect::<Vec<_>>();
        if let Some(archive) = lua_archive {
            panacea.push((PANACEA_LUA_BACKEND.into(), decode_archive(archive)?));
        }
        Self::prepare_sources(None, panacea, root, game, inputs, content, observer)
    }

    /// Reads the files of the mods and writes the settings for them.
    pub(super) fn prepare_sources(
        dll: Option<Vec<u8>>,
        panacea: Vec<(String, Vec<u8>)>,
        root: &Path,
        game: &str,
        inputs: BackendInputs<'_>,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let game = supported_game(game)?;
        if (!inputs.needs_lua() && inputs.plugins.is_empty() && inputs.overlays.is_empty())
            || inputs.scripts.len() > MAX_SCRIPTS
            || inputs.modules.len() > MAX_MODULES
            || inputs.plugins.len() > MAX_PLUGINS
            || inputs.overlays.len() > MAX_OVERLAYS
        {
            return Err(Error::Invalid("empty or oversized native profile"));
        }
        let sources = read_scripts(inputs.scripts, content, observer)?;
        let modules = prepare_modules(inputs.modules, content, observer)?;
        let plugin_destinations = inputs
            .plugins
            .iter()
            .map(|plugin| plugin.destination.clone())
            .collect();
        let overlay_destinations = inputs
            .overlays
            .iter()
            .map(|overlay| overlay.destination.clone())
            .collect();
        let mut plugins = Vec::new();
        let mut overlays = Vec::new();
        let mut kept_workspace = None;
        let profile_data = match inputs.profile_cache {
            Some((cache_root, key))
                if !inputs.plugins.is_empty() || !inputs.overlays.is_empty() =>
            {
                Some(profile_cache::prepare(
                    cache_root, root, key, &inputs, content, observer,
                )?)
            }
            _ => {
                plugins = prepare_plugins(inputs.plugins, content, observer)?;
                if !inputs.overlays.is_empty() {
                    let workspace = tempfile::Builder::new()
                        .prefix("moogle-overlay-stage-")
                        .tempdir()?;
                    overlays = prepare_overlays(&inputs, content, workspace.path(), observer)?;
                    kept_workspace = Some(workspace);
                }
                None
            }
        };
        let (config, dispatcher) = if inputs.needs_lua() {
            (
                configuration(root, game)?.into_bytes(),
                dispatcher(&sources).into_bytes(),
            )
        } else {
            (Vec::new(), Vec::new())
        };
        Ok(Self {
            game,
            dll,
            panacea,
            config,
            dispatcher,
            modules,
            plugins,
            overlays,
            plugin_destinations,
            overlay_destinations,
            profile_data,
            workspace: kept_workspace,
        })
    }
}
