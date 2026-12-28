//! The files of Panacea and LuaBackend that will be installed.

use moogle_adapter_api::{ContentProvider, Observer};
use moogle_domain::Digest;
use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeKind, inspect_pe};
use sha2::{Digest as _, Sha256};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use super::configuration::{configuration, dispatcher, supported_game};
#[cfg(test)]
use super::files::PANACEA_RUNTIME;
use super::files::{ARCHIVE_SHA256, ARCHIVE_SIZE, PANACEA_LUA_BACKEND};
use super::inputs::{
    BackendInputs, MAX_PLUGIN_BYTES, MAX_PLUGINS, MAX_SCRIPTS, MAX_TOTAL_PLUGIN_BYTES,
    MAX_TOTAL_SOURCE, Plugin, PluginFileKind, Script,
};
use super::overlays::{MAX_OVERLAYS, PreparedOverlay, prepare_overlays};
use super::profile_cache;
use crate::error::{Error, Result};
#[cfg(test)]
use crate::games::KH1_GAME;
use crate::progress::check;

#[cfg(test)]
fn synthetic_amd64_dll(marker: u8) -> Vec<u8> {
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

/// Private fields prevent callers from staging arbitrary native files.
pub struct BackendFiles {
    pub(super) game: &'static str,
    pub(super) dll: Option<Vec<u8>>,
    pub(super) panacea: Vec<(String, Vec<u8>)>,
    pub(super) config: Vec<u8>,
    pub(super) dispatcher: Vec<u8>,
    pub(super) plugins: Vec<(String, Vec<u8>)>,
    pub(super) overlays: Vec<PreparedOverlay>,
    /// Destinations of the reviewed plugins and overlays, wherever they are.
    pub(super) plugin_destinations: Vec<String>,
    pub(super) overlay_destinations: Vec<String>,
    /// Published profile data that replaces copies inside the installation.
    pub(super) profile_data: Option<PathBuf>,
    _overlay_workspace: Option<TempDir>,
}

impl BackendFiles {
    #[cfg(test)]
    pub(crate) fn synthetic(root: &Path) -> Self {
        Self::synthetic_for(root, KH1_GAME)
    }

    #[cfg(test)]
    pub(crate) fn synthetic_for(root: &Path, game: &str) -> Self {
        let game = supported_game(game).unwrap();
        Self {
            game,
            dll: Some(b"synthetic fixture, never executed".to_vec()),
            panacea: Vec::new(),
            config: configuration(root, game).unwrap().into_bytes(),
            dispatcher: dispatcher(&[("fixture.lua".into(), "function _OnFrame() end".into())])
                .into_bytes(),
            plugins: Vec::new(),
            overlays: Vec::new(),
            plugin_destinations: Vec::new(),
            overlay_destinations: Vec::new(),
            profile_data: None,
            _overlay_workspace: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn synthetic_existing(root: &Path) -> Self {
        let mut files = Self::synthetic(root);
        files.dll = None;
        files
    }

    #[cfg(test)]
    pub(crate) fn synthetic_managed_panacea(
        root: &Path,
        game: &str,
        inputs: BackendInputs<'_>,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let panacea = moogle_external_tools::panacea::destinations()
            .map(|destination| {
                let bytes = if destination == PANACEA_RUNTIME {
                    synthetic_amd64_dll(0x31)
                } else {
                    format!("fixture:{destination}").into_bytes()
                };
                (destination.to_owned(), bytes)
            })
            .collect();
        Self::prepare_sources(None, panacea, root, game, inputs, content, observer)
    }

    pub fn prepare(
        archive: &[u8],
        root: &Path,
        game: &str,
        scripts: &[Script],
        plugins: &[Plugin],
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Self::prepare_with_overlays(
            archive,
            root,
            game,
            BackendInputs::new(scripts, plugins, &[]),
            content,
            observer,
        )
    }

    pub fn prepare_with_overlays(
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

    pub fn prepare_existing(
        root: &Path,
        game: &str,
        scripts: &[Script],
        plugins: &[Plugin],
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Self::prepare_existing_with_overlays(
            root,
            game,
            BackendInputs::new(scripts, plugins, &[]),
            content,
            observer,
        )
    }

    pub fn prepare_existing_with_overlays(
        root: &Path,
        game: &str,
        inputs: BackendInputs<'_>,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Self::prepare_sources(None, Vec::new(), root, game, inputs, content, observer)
    }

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

    fn prepare_sources(
        dll: Option<Vec<u8>>,
        panacea: Vec<(String, Vec<u8>)>,
        root: &Path,
        game: &str,
        inputs: BackendInputs<'_>,
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let game = supported_game(game)?;
        if (inputs.scripts.is_empty() && inputs.plugins.is_empty() && inputs.overlays.is_empty())
            || inputs.scripts.len() > MAX_SCRIPTS
            || inputs.plugins.len() > MAX_PLUGINS
            || inputs.overlays.len() > MAX_OVERLAYS
        {
            return Err(Error::Invalid("empty or oversized native profile"));
        }
        let mut sources = Vec::new();
        let mut total = 0;
        for (index, script) in inputs.scripts.iter().enumerate() {
            check(
                observer,
                "preparing-lua",
                index as u64,
                inputs.scripts.len() as u64,
            )?;
            total += script.content.size;
            if script.content.size > moogle_lua_runtime::MAX_SOURCE_BYTES as u64
                || total > MAX_TOTAL_SOURCE
            {
                return Err(Error::Invalid("Lua source limit"));
            }
            let mut bytes = SourceBytes {
                bytes: Vec::new(),
                limit: script.content.size as usize,
            };
            content.copy_to(&script.content, &mut bytes)?;
            if bytes.bytes.len() != bytes.limit
                || Digest::new(Sha256::digest(&bytes.bytes).into()) != script.content.digest
            {
                return Err(Error::Changed);
            }
            moogle_lua_runtime::validate_source(&bytes.bytes)
                .map_err(|e| Error::Executable(format!("{}: {e}", script.target)))?;
            let source = String::from_utf8(bytes.bytes)
                .map_err(|_| Error::Invalid("Lua must be UTF-8 source"))?;
            sources.push((script.target.clone(), source));
        }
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
        let mut overlay_workspace = None;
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
                    overlay_workspace = Some(workspace);
                }
                None
            }
        };
        Ok(Self {
            game,
            dll,
            panacea,
            config: if inputs.scripts.is_empty() {
                Vec::new()
            } else {
                configuration(root, game)?.into_bytes()
            },
            dispatcher: if inputs.scripts.is_empty() {
                Vec::new()
            } else {
                dispatcher(&sources).into_bytes()
            },
            plugins,
            overlays,
            plugin_destinations,
            overlay_destinations,
            profile_data,
            _overlay_workspace: overlay_workspace,
        })
    }
}

/// Reads the reviewed native files and checks every DLL without loading it.
pub(crate) fn prepare_plugins(
    plugins: &[Plugin],
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<(String, Vec<u8>)>> {
    let mut prepared = Vec::with_capacity(plugins.len());
    let mut total = 0_u64;
    for (index, plugin) in plugins.iter().enumerate() {
        check(
            observer,
            "preparing-native-plugins",
            index as u64,
            plugins.len() as u64,
        )?;
        total = total.saturating_add(plugin.content.size);
        if plugin.content.size == 0
            || plugin.content.size > MAX_PLUGIN_BYTES
            || total > MAX_TOTAL_PLUGIN_BYTES
        {
            return Err(Error::Invalid("native plugin size limit"));
        }
        let mut bytes = SourceBytes {
            bytes: Vec::new(),
            limit: plugin.content.size as usize,
        };
        content.copy_to(&plugin.content, &mut bytes)?;
        if bytes.bytes.len() != bytes.limit
            || Digest::new(Sha256::digest(&bytes.bytes).into()) != plugin.content.digest
        {
            return Err(Error::Changed);
        }
        if plugin.kind == PluginFileKind::Dll {
            let header = inspect_pe(&mut Cursor::new(&bytes.bytes), DEFAULT_MAX_PE_OFFSET)
                .map_err(|error| {
                    Error::Executable(format!("{} is not a valid PE file: {error}", plugin.target))
                })?;
            if header.machine != Machine::Amd64
                || header.kind != PeKind::Pe32Plus
                || !header.is_dll()
            {
                return Err(Error::Executable(format!(
                    "{} is not an AMD64 Windows DLL",
                    plugin.target
                )));
            }
        }
        prepared.push((plugin.destination.clone(), bytes.bytes));
    }
    Ok(prepared)
}

pub(super) fn decode_archive(archive: &[u8]) -> Result<Vec<u8>> {
    if archive.len() != ARCHIVE_SIZE || format!("{:x}", Sha256::digest(archive)) != ARCHIVE_SHA256 {
        return Err(Error::Invalid("LuaBackend download hash mismatch"));
    }
    let mut zip =
        zip::ZipArchive::new(Cursor::new(archive)).map_err(|e| Error::Executable(e.to_string()))?;
    if zip.len() != 2 {
        return Err(Error::Invalid("LuaBackend archive layout"));
    }
    let mut entry = zip
        .by_name("DBGHELP.dll")
        .map_err(|e| Error::Executable(e.to_string()))?;
    if entry.size() != 935424 {
        return Err(Error::Invalid("LuaBackend DLL size"));
    }
    let mut dll = Vec::new();
    (&mut entry).take(935425).read_to_end(&mut dll)?;
    if dll.len() != 935424 || !dll.starts_with(b"MZ") {
        return Err(Error::Invalid("LuaBackend DLL content"));
    }
    Ok(dll)
}

struct SourceBytes {
    bytes: Vec<u8>,
    limit: usize,
}

impl Write for SourceBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.bytes.len().saturating_add(bytes.len()) > self.limit {
            return Err(std::io::Error::other("Lua content size exceeded"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
