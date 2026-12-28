//! Looks at the loader that is already in the game folder.

use moogle_adapter_api::Observer;
use moogle_domain::Digest;
use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeKind, inspect_pe};
use std::fs::File;
use std::path::Path;

use super::files::{
    ARCHIVE_SHA256, PANACEA_LUA_BACKEND, PANACEA_MOD_DIR, PANACEA_RUNTIME, PANACEA_SETTINGS,
    VERSION,
};
use super::inspect::{Needs, inspect_requirements};
use super::overlays::MAX_OVERLAYS;
use crate::error::{Error, Result};
use crate::io;

/// One loader file or download, identified by its SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeCode {
    pub name: String,
    pub digest: String,
    /// Backed up and put aside while the profile is active, instead of run.
    pub replaced: bool,
}

/// Exact originals reviewed before consent. Managed replacements retain their
/// journaled originals across profile switches, rather than adopting our DLL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaderState {
    pub(super) originals: Vec<(String, Option<Digest>)>,
    pub(super) runtime: RuntimeState,
    pub(super) game: &'static str,
    pub(super) needs_lua: bool,
    pub(super) modules: Vec<String>,
    pub(super) plugins: Vec<String>,
    pub(super) overlays: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RuntimeState {
    Standalone,
    PanaceaRequired,
    ExistingPanacea {
        identity: Vec<(String, Digest)>,
        has_lua_backend: bool,
        managed: bool,
    },
}

impl LoaderState {
    pub fn originals(&self) -> &[(String, Option<Digest>)] {
        &self.originals
    }

    pub fn replacement_files(&self) -> Vec<String> {
        self.originals
            .iter()
            .filter(|(_, digest)| digest.is_some())
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn reuses_existing_runtime(&self) -> bool {
        matches!(
            self.runtime,
            RuntimeState::ExistingPanacea { managed: false, .. }
        )
    }

    pub fn runtime_identity(&self) -> &[(String, Digest)] {
        match &self.runtime {
            RuntimeState::Standalone | RuntimeState::PanaceaRequired => &[],
            RuntimeState::ExistingPanacea { identity, .. } => identity,
        }
    }

    /// Loader code that this profile runs, downloads or temporarily replaces.
    /// Settings are data and are left out.
    pub fn runtime_code(&self) -> Vec<RuntimeCode> {
        let entry = |name: &str, digest: String, replaced| RuntimeCode {
            name: name.to_owned(),
            digest,
            replaced,
        };
        let installed = self
            .runtime_identity()
            .iter()
            .filter(|(name, _)| name != PANACEA_SETTINGS)
            .map(|(name, digest)| entry(name, digest.to_string(), false));
        let replaced = self.originals.iter().filter_map(|(name, digest)| {
            let digest = (*digest)?;
            name.to_ascii_lowercase()
                .ends_with(".dll")
                .then(|| entry(name, digest.to_string(), true))
        });
        let mut code = installed.chain(replaced).collect::<Vec<_>>();
        let install_panacea = self.requires_panacea_install();
        if install_panacea {
            code.push(entry(
                &format!("Panacea {}", moogle_external_tools::panacea::VERSION),
                moogle_external_tools::panacea::ARCHIVE_SHA256.to_owned(),
                false,
            ));
        }
        if self.needs_lua && (install_panacea || !self.reuses_existing_runtime()) {
            code.push(entry(
                &format!("LuaBackend Hook {VERSION}"),
                ARCHIVE_SHA256.to_owned(),
                false,
            ));
        }
        code
    }

    pub fn requires_panacea_install(&self) -> bool {
        matches!(
            self.runtime,
            RuntimeState::PanaceaRequired | RuntimeState::ExistingPanacea { managed: true, .. }
        )
    }

    pub(super) fn needs_panacea(&self) -> bool {
        !self.plugins.is_empty() || !self.overlays.is_empty()
    }

    #[must_use]
    pub fn uses_profile_cache(&self) -> bool {
        self.needs_panacea()
    }

    pub(super) fn has_lua_backend(&self) -> bool {
        matches!(
            self.runtime,
            RuntimeState::ExistingPanacea {
                has_lua_backend: true,
                ..
            }
        )
    }

    /// Whether the game is still as it was when it was reviewed.
    pub(crate) fn revalidate(&self, root: &Path, observer: &mut Observer<'_>) -> Result<bool> {
        let actual = inspect_requirements(
            root,
            &[],
            Needs {
                game: self.game,
                lua: self.needs_lua,
                modules: self.modules.clone(),
                plugins: self.plugins.clone(),
                overlays: self.overlays.clone(),
            },
            observer,
        )?;
        Ok(actual == self.after_owned_restore())
    }

    pub(super) fn after_owned_restore(&self) -> Self {
        let mut state = self.clone();
        if matches!(
            state.runtime,
            RuntimeState::ExistingPanacea { managed: true, .. }
        ) {
            state.runtime = RuntimeState::PanaceaRequired;
        }
        state
    }
}

pub(super) fn present(root: &Path, name: &str) -> Result<bool> {
    match std::fs::symlink_metadata(root.join(name)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn validated_amd64_dll(root: &Path, name: &str, observer: &mut Observer<'_>) -> Result<Digest> {
    let path = io::file(root, Path::new(name))?;
    if std::fs::metadata(&path)?.len() > 64 * 1024 * 1024 {
        return Err(Error::Invalid("existing runtime DLL exceeds size limit"));
    }
    let header = inspect_pe(&mut File::open(&path)?, DEFAULT_MAX_PE_OFFSET)
        .map_err(|error| Error::Runtime(format!("Invalid {name}: {error}")))?;
    if header.machine != Machine::Amd64 || header.kind != PeKind::Pe32Plus || !header.is_dll() {
        return Err(Error::Runtime(format!(
            "{name} is not an AMD64 Windows DLL"
        )));
    }
    io::hash(&path, observer)
}

pub(super) fn runtime_state(
    root: &Path,
    needs_lua: bool,
    needs_panacea: bool,
    managed_panacea: bool,
    settings_identity: Option<Digest>,
    observer: &mut Observer<'_>,
) -> Result<RuntimeState> {
    let settings = present(root, PANACEA_SETTINGS)?;
    let panacea = present(root, PANACEA_RUNTIME)?;
    let lua_backend = present(root, PANACEA_LUA_BACKEND)?;
    if !settings && !lua_backend {
        if needs_panacea {
            if panacea {
                return Err(Error::Runtime(
                    "An incomplete Panacea installation is present. Repair or remove it with its original installer before playing."
                        .into(),
                ));
            }
            return Ok(RuntimeState::PanaceaRequired);
        }
        // An opaque `LUA_RUNTIME` alone remains eligible for the existing
        // explicit backup-and-replace Lua flow; it is not proof of Panacea.
        return Ok(RuntimeState::Standalone);
    }
    if !settings || !panacea {
        return Err(Error::Runtime(
            "An incomplete Panacea installation is present. Repair or remove it with its original installer before playing."
                .into(),
        ));
    }
    if needs_lua && !lua_backend {
        return Err(Error::Runtime(
            "This profile contains Lua scripts, but the existing Panacea installation has no LuaBackend.dll. Install LuaBackend with its official installer, then retry."
                .into(),
        ));
    }
    let settings_path = io::file(root, Path::new(PANACEA_SETTINGS))?;
    let settings_length = std::fs::metadata(&settings_path)?.len();
    if settings_length == 0 || settings_length > 64 * 1024 {
        return Err(Error::Invalid("Panacea settings size limit"));
    }
    let settings_text = std::fs::read_to_string(&settings_path)
        .map_err(|_| Error::Invalid("Panacea settings must be UTF-8 text"))?;
    let mod_paths = settings_text
        .lines()
        .filter_map(|line| {
            line.split_once('=')
                .filter(|(key, _)| key.trim() == "mod_path")
                .map(|(_, value)| value.trim())
        })
        .collect::<Vec<_>>();
    if mod_paths.is_empty() || mod_paths.iter().any(|value| value.is_empty()) {
        return Err(Error::Runtime(
            "Panacea settings do not declare a mod_path. Repair the existing installation before playing."
                .into(),
        ));
    }
    if needs_panacea && mod_paths.len() != 1 {
        return Err(Error::Runtime(
            "Panacea settings must contain exactly one mod_path entry before profile overlays can be activated."
                .into(),
        ));
    }
    let mut identity = vec![
        (
            PANACEA_RUNTIME.into(),
            validated_amd64_dll(root, PANACEA_RUNTIME, observer)?,
        ),
        (
            PANACEA_SETTINGS.into(),
            settings_identity.unwrap_or(io::hash(&settings_path, observer)?),
        ),
    ];
    if lua_backend {
        identity.push((
            PANACEA_LUA_BACKEND.into(),
            validated_amd64_dll(root, PANACEA_LUA_BACKEND, observer)?,
        ));
    }
    Ok(RuntimeState::ExistingPanacea {
        identity: if managed_panacea {
            Vec::new()
        } else {
            identity
        },
        has_lua_backend: lua_backend,
        managed: managed_panacea,
    })
}

pub(super) fn inspect_managed_panacea_tree(
    root: &Path,
    managed: &[(String, Option<Digest>)],
) -> Result<()> {
    let directory = root.join(PANACEA_MOD_DIR);
    match std::fs::symlink_metadata(&directory) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
        Ok(_) => (),
    }
    io::root(&directory)?;
    let mut pending = vec![directory];
    let mut entries = 0_usize;
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(directory)? {
            let entry = entry?;
            entries += 1;
            if entries > MAX_OVERLAYS.saturating_mul(2) {
                return Err(Error::Invalid("managed Panacea tree exceeds entry limit"));
            }
            let metadata = std::fs::symlink_metadata(entry.path())?;
            if metadata.file_type().is_dir() {
                io::root(&entry.path())?;
                pending.push(entry.path());
                continue;
            }
            let relative = entry
                .path()
                .strip_prefix(root)
                .map_err(|_| Error::Invalid("plugin path escaped installation"))?
                .to_string_lossy()
                .replace('\\', "/");
            io::file(root, Path::new(&relative))?;
            if !managed
                .iter()
                .any(|(path, _)| path.replace('\\', "/").eq_ignore_ascii_case(&relative))
            {
                return Err(Error::Runtime(format!(
                    "An unmanaged file exists in {PANACEA_MOD_DIR}: {relative}. Move it outside the manager-owned directory before playing."
                )));
            }
        }
    }
    Ok(())
}
