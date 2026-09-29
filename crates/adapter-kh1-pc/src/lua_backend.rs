//! Optional Panacea/LuaBackend integration. Native code is explicitly trusted
//! and is never executed in our restricted worker. Structurally validated existing
//! runtimes can be reused without replacing their binaries.
use super::*;
use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeKind, inspect_pe};
use std::io::{Cursor, Read};

pub const VERSION: &str = "v1.9.1-hook";
pub const DOWNLOAD: &str =
    "https://github.com/Sirius902/LuaBackend/releases/download/v1.9.1-hook/DBGHELP.zip";
pub const ARCHIVE_SHA256: &str = "61889ff6f7af080d9f65db8c5ded8e3521311999aaa23e2b62d9cf172d818fd0";
pub const ARCHIVE_SIZE: usize = 440843;
pub const SCRIPT_DIR: &str = ".moogle-lua-kh1";
pub const PANACEA_MOD_DIR: &str = ".moogle-panacea";
pub const OWNED_FILES: [&str; 3] = [
    "DBGHELP.dll",
    "LuaBackend.toml",
    ".moogle-lua-kh1/profile.lua",
];
const PANACEA_SETTINGS: &str = "panacea_settings.txt";
const PANACEA_RUNTIME: &str = "DBGHELP.dll";
const PANACEA_LUA_BACKEND: &str = "LuaBackend.dll";
const MAX_SCRIPTS: usize = 128;
const MAX_TOTAL_SOURCE: u64 = 4 * 1024 * 1024;
const MAX_PLUGINS: usize = 64;
const MAX_PLUGIN_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PLUGIN_COMPANION_BYTES: u64 = 4 * 1024 * 1024;
const MAX_TOTAL_PLUGIN_BYTES: u64 = 256 * 1024 * 1024;
const MAX_OVERLAYS: usize = 50_000;
const MAX_OVERLAY_BYTES: u64 = 512 * 1024 * 1024;
const MAX_TOTAL_OVERLAY_BYTES: u64 = 16 * 1024 * 1024 * 1024;

/// Returns whether a transaction destination is owned by the runtime support
/// implemented in this module. Keep this next to destination construction so
/// recovery cannot reject files that the adapter itself installed.
pub fn is_managed_install_path(path: &str) -> bool {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    if OWNED_FILES
        .iter()
        .copied()
        .chain([PANACEA_SETTINGS, PANACEA_LUA_BACKEND])
        .chain(moogle_external_tools::panacea::destinations())
        .any(|owned| owned.eq_ignore_ascii_case(&path))
    {
        return true;
    }

    let Some(relative) = path.strip_prefix(&format!("{PANACEA_MOD_DIR}/")) else {
        return false;
    };
    if relative.is_empty() || relative.len() > 4_096 {
        return false;
    }
    let mut components = relative.split('/');
    if !matches!(
        components.next(),
        Some("kh1" | "recom" | "kh2" | "bbs" | "kh3d")
    ) {
        return false;
    }
    let remainder = components.collect::<Vec<_>>();
    !remainder.is_empty()
        && remainder.iter().all(|component| {
            !component.is_empty()
                && *component != "."
                && *component != ".."
                && component.len() <= 255
                && !component.contains(':')
        })
}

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

#[derive(Debug, Clone)]
pub struct Script {
    pub target: String,
    pub content: ContentRef,
}

#[derive(Debug, Clone)]
pub struct Plugin {
    pub target: String,
    pub destination: String,
    pub content: ContentRef,
    kind: PluginFileKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PluginFileKind {
    Dll,
    Companion,
}

#[derive(Debug, Clone)]
pub struct Overlay {
    pub(super) destination: String,
    pub(super) content: OverlayContent,
}

#[derive(Debug, Clone)]
pub(super) enum OverlayContent {
    Direct(ContentRef),
    Original(AssetTarget),
    OriginalListPatch {
        source: AssetTarget,
        kind: ListPatchKind,
        patches: Vec<ContentRef>,
    },
    Archive {
        base: Option<ContentRef>,
        recipe: ArchiveRecipe,
    },
    OriginalArchive {
        source: AssetTarget,
        recipe: ArchiveRecipe,
    },
}

pub struct BackendInputs<'a> {
    scripts: &'a [Script],
    plugins: &'a [Plugin],
    overlays: &'a [Overlay],
    originals: Option<&'a dyn OriginalAssetProvider>,
}

impl<'a> BackendInputs<'a> {
    pub fn new(scripts: &'a [Script], plugins: &'a [Plugin], overlays: &'a [Overlay]) -> Self {
        Self {
            scripts,
            plugins,
            overlays,
            originals: None,
        }
    }

    pub fn with_originals(mut self, originals: &'a dyn OriginalAssetProvider) -> Self {
        self.originals = Some(originals);
        self
    }
}

pub(super) fn overlay(game: &str, target: &str, content: ContentRef) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty()
        || target.len() > 4_096
        || content.size == 0
        || content.size > MAX_OVERLAY_BYTES
    {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::Direct(content),
    })
}

pub(super) fn archive_overlay(
    game: &str,
    target: &str,
    base: Option<ContentRef>,
    recipe: ArchiveRecipe,
) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty() || target.len() > 4_096 {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::Archive { base, recipe },
    })
}

pub(super) fn original_overlay(game: &str, target: &str, source: AssetTarget) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty() || target.len() > 4_096 {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::Original(source),
    })
}

pub(super) fn original_list_patch_overlay(
    game: &str,
    target: &str,
    source: AssetTarget,
    kind: ListPatchKind,
    patches: Vec<ContentRef>,
) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty() || target.len() > 4_096 || patches.is_empty() {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::OriginalListPatch {
            source,
            kind,
            patches,
        },
    })
}

pub(super) fn original_archive_overlay(
    game: &str,
    target: &str,
    source: AssetTarget,
    recipe: ArchiveRecipe,
) -> Result<Overlay> {
    let game = runtime_game(game)?;
    if target.is_empty() || target.len() > 4_096 {
        return Err(Error::Unsupported(target.to_owned()));
    }
    Ok(Overlay {
        destination: format!("{PANACEA_MOD_DIR}/{game}/{target}"),
        content: OverlayContent::OriginalArchive { source, recipe },
    })
}

/// Every operation has exactly one destination: container adapter or Lua host.
/// Same-path conflicts keep the last winner, preserving low-to-high precedence.
pub fn partition(plan: &PatchPlan, game: &str) -> Result<(PatchPlan, Vec<Script>, Vec<Plugin>)> {
    let runtime_game = runtime_game(game)?;
    let mut assets = Vec::new();
    let mut optional_assets = Vec::new();
    let mut scripts = BTreeMap::new();
    let mut plugins = BTreeMap::new();
    for (order, operation) in plan.operations().iter().enumerate() {
        let AssetTarget::Path(path) = &operation.target else {
            if plan.target_is_optional(order) {
                optional_assets.push(assets.len());
            }
            assets.push(operation.clone());
            continue;
        };
        let lower = path.as_str().to_ascii_lowercase();
        let plugin_name = lower
            .strip_prefix("dlls/")
            .or_else(|| lower.strip_prefix("dll/"));
        if !lower.starts_with("scripts/") && plugin_name.is_none() {
            if plan.target_is_optional(order) {
                optional_assets.push(assets.len());
            }
            assets.push(operation.clone());
            continue;
        }
        let (PatchAction::Replace(content) | PatchAction::Add(content)) = &operation.action else {
            return Err(Error::Unsupported(path.to_string()));
        };
        if let Some(filename) = plugin_name {
            let leaf = filename.rsplit('/').next().unwrap_or_default();
            let extension = leaf.rsplit_once('.').map(|(_, extension)| extension);
            let kind = match extension {
                Some("dll") => PluginFileKind::Dll,
                Some("cfg" | "ini" | "json" | "toml" | "txt") => PluginFileKind::Companion,
                _ => return Err(Error::Unsupported(path.to_string())),
            };
            let size_limit = match kind {
                PluginFileKind::Dll => MAX_PLUGIN_BYTES,
                PluginFileKind::Companion => MAX_PLUGIN_COMPANION_BYTES,
            };
            if filename.is_empty()
                || filename.len() > 4_096
                || filename.split('/').any(|component| {
                    component.is_empty()
                        || component == "."
                        || component == ".."
                        || component.starts_with('.')
                        || component.len() > 255
                        || component.contains(':')
                })
                || leaf
                    .rsplit_once('.')
                    .is_none_or(|(stem, _)| stem.is_empty())
                || content.size == 0
                || content.size > size_limit
            {
                return Err(Error::Unsupported(path.to_string()));
            }
            plugins.insert(
                filename.to_owned(),
                (
                    order,
                    Plugin {
                        target: path.to_string(),
                        destination: format!("{PANACEA_MOD_DIR}/{runtime_game}/dll/{filename}"),
                        content: content.clone(),
                        kind,
                    },
                ),
            );
            continue;
        }
        let filename = &lower[8..];
        if filename.is_empty()
            || filename.contains('/')
            || !filename.ends_with(".lua")
            || content.size == 0
            || content.size > moogle_lua_runtime::MAX_SOURCE_BYTES as u64
        {
            return Err(Error::Unsupported(path.to_string()));
        }
        scripts.insert(
            lower,
            (
                order,
                Script {
                    target: path.to_string(),
                    content: content.clone(),
                },
            ),
        );
    }
    let mut ordered: Vec<_> = scripts.into_values().collect();
    ordered.sort_by_key(|(order, _)| *order);
    let scripts: Vec<_> = ordered.into_iter().map(|(_, script)| script).collect();
    if scripts.len() > MAX_SCRIPTS
        || scripts.iter().map(|s| s.content.size).sum::<u64>() > MAX_TOTAL_SOURCE
    {
        return Err(Error::Invalid("Lua profile exceeds script limits"));
    }
    let mut ordered: Vec<_> = plugins.into_values().collect();
    ordered.sort_by_key(|(order, _)| *order);
    let plugins: Vec<_> = ordered.into_iter().map(|(_, plugin)| plugin).collect();
    if plugins.len() > MAX_PLUGINS
        || plugins.iter().map(|p| p.content.size).sum::<u64>() > MAX_TOTAL_PLUGIN_BYTES
    {
        return Err(Error::Invalid("native plugin profile exceeds limits"));
    }
    Ok((
        PatchPlan::new_with_optional_targets(plan.installation(), assets, optional_assets)
            .map_err(|_| Error::Invalid("asset plan size"))?,
        scripts,
        plugins,
    ))
}

/// Exact originals reviewed before consent. Managed replacements retain their
/// journaled originals across profile switches, rather than adopting our DLL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaderState {
    originals: Vec<(String, Option<Digest>)>,
    runtime: RuntimeState,
    game: &'static str,
    needs_lua: bool,
    plugins: Vec<String>,
    overlays: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RuntimeState {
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

    pub fn requires_panacea_install(&self) -> bool {
        matches!(
            self.runtime,
            RuntimeState::PanaceaRequired | RuntimeState::ExistingPanacea { managed: true, .. }
        )
    }

    fn needs_panacea(&self) -> bool {
        !self.plugins.is_empty() || !self.overlays.is_empty()
    }

    #[must_use]
    pub fn uses_profile_cache(&self) -> bool {
        self.needs_panacea()
    }

    fn has_lua_backend(&self) -> bool {
        matches!(
            self.runtime,
            RuntimeState::ExistingPanacea {
                has_lua_backend: true,
                ..
            }
        )
    }

    pub(crate) fn revalidate(&self, root: &Path, observer: &mut Observer<'_>) -> Result<bool> {
        let actual = inspect_requirements(
            root,
            &[],
            self.game,
            self.needs_lua,
            &self.plugins,
            &self.overlays,
            observer,
        )?;
        Ok(actual == self.after_owned_restore())
    }

    fn after_owned_restore(&self) -> Self {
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

fn present(root: &Path, name: &str) -> Result<bool> {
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

fn runtime_state(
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
        // An opaque DBGHELP.dll alone remains eligible for the existing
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

fn inspect_managed_panacea_tree(root: &Path, managed: &[(String, Option<Digest>)]) -> Result<()> {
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

/// Inspection only: existing runtime/configuration can be backed up after
/// explicit consent. Other loader types and unmanaged native files still block.
/// `managed` must come from a verified committed transaction, never the renderer.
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

fn inspect_requirements(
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

/// Private fields prevent callers from staging arbitrary native files.
pub struct BackendFiles {
    game: &'static str,
    dll: Option<Vec<u8>>,
    panacea: Vec<(String, Vec<u8>)>,
    config: Vec<u8>,
    dispatcher: Vec<u8>,
    plugins: Vec<(String, Vec<u8>)>,
    overlays: Vec<PreparedOverlay>,
    _overlay_workspace: Option<TempDir>,
}

struct PreparedOverlay {
    destination: String,
    path: PathBuf,
    size: u64,
    digest: Digest,
}
impl BackendFiles {
    #[cfg(test)]
    pub(super) fn synthetic(root: &Path) -> Self {
        Self::synthetic_for(root, GAME)
    }

    #[cfg(test)]
    pub(super) fn synthetic_for(root: &Path, game: &str) -> Self {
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
            _overlay_workspace: None,
        }
    }

    #[cfg(test)]
    pub(super) fn synthetic_existing(root: &Path) -> Self {
        let mut files = Self::synthetic(root);
        files.dll = None;
        files
    }

    #[cfg(test)]
    pub(super) fn synthetic_managed_panacea(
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
        let mut prepared_plugins = Vec::new();
        let mut plugin_total = 0_u64;
        for (index, plugin) in inputs.plugins.iter().enumerate() {
            check(
                observer,
                "preparing-native-plugins",
                index as u64,
                inputs.plugins.len() as u64,
            )?;
            plugin_total = plugin_total.saturating_add(plugin.content.size);
            if plugin.content.size == 0
                || plugin.content.size > MAX_PLUGIN_BYTES
                || plugin_total > MAX_TOTAL_PLUGIN_BYTES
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
                        Error::Executable(format!(
                            "{} is not a valid PE file: {error}",
                            plugin.target
                        ))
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
            prepared_plugins.push((plugin.destination.clone(), bytes.bytes));
        }
        let overlay_workspace = if inputs.overlays.is_empty() {
            None
        } else {
            Some(
                tempfile::Builder::new()
                    .prefix("moogle-overlay-stage-")
                    .tempdir()?,
            )
        };
        let mut archive_sequence = 0_u64;
        let mut overlay_total = 0_u64;
        let mut prepared_overlays = Vec::with_capacity(inputs.overlays.len());
        for (index, overlay) in inputs.overlays.iter().enumerate() {
            check(
                observer,
                "preparing-panacea-overlays",
                index as u64,
                inputs.overlays.len() as u64,
            )?;
            let workspace = overlay_workspace
                .as_ref()
                .ok_or(Error::Invalid("overlay workspace"))?
                .path();
            let path = match &overlay.content {
                OverlayContent::Direct(source) => {
                    if source.size == 0 || source.size > MAX_OVERLAY_BYTES {
                        return Err(Error::Invalid("data overlay size limit"));
                    }
                    let path = workspace.join(format!("overlay-{index}.bin"));
                    let mut file = File::create_new(&path)?;
                    copy_verified_content(content, source, &mut file, observer)?;
                    file.sync_all()?;
                    path
                }
                OverlayContent::Original(source) => {
                    let originals = inputs
                        .originals
                        .ok_or_else(|| Error::Unsupported("original source overlay".into()))?;
                    let size = originals.original_asset_size(source)?;
                    if size == 0 || size > MAX_OVERLAY_BYTES {
                        return Err(Error::Invalid("data overlay size limit"));
                    }
                    let bytes = originals.read_original_asset(source, observer)?;
                    if bytes.len() as u64 != size {
                        return Err(Error::Changed);
                    }
                    let path = workspace.join(format!("overlay-{index}-original.bin"));
                    let mut file = File::create_new(&path)?;
                    file.write_all(&bytes)?;
                    file.sync_all()?;
                    path
                }
                OverlayContent::OriginalListPatch {
                    source,
                    kind,
                    patches,
                } => {
                    let originals = inputs
                        .originals
                        .ok_or_else(|| Error::Unsupported("original source overlay".into()))?;
                    let size = originals.original_asset_size(source)?;
                    if size == 0 || size > MAX_OVERLAY_BYTES {
                        return Err(Error::Invalid("data overlay size limit"));
                    }
                    let bytes = originals.read_original_asset(source, observer)?;
                    if bytes.len() as u64 != size {
                        return Err(Error::Changed);
                    }
                    let bytes = apply_root_list_patches(kind, patches, bytes, content, observer)
                        .map_err(|error| {
                            Error::Runtime(format!(
                                "could not prepare data overlay '{}': {error}",
                                overlay.destination
                            ))
                        })?;
                    let path = workspace.join(format!("overlay-{index}-list.bin"));
                    let mut file = File::create_new(&path)?;
                    file.write_all(&bytes)?;
                    file.sync_all()?;
                    path
                }
                OverlayContent::Archive { base, recipe } => {
                    if base.is_none() && !archive_recipe_can_create(recipe) {
                        return Err(Error::Invalid("new BAR recipe needs an existing base"));
                    }
                    let input_path = workspace.join(format!("overlay-{index}-input.bar"));
                    if let Some(source) = base {
                        if source.size == 0 || source.size > MAX_OVERLAY_BYTES {
                            return Err(Error::Invalid("data overlay size limit"));
                        }
                        let mut input = File::create_new(&input_path)?;
                        copy_verified_content(content, source, &mut input, observer)?;
                        input.sync_all()?;
                    } else {
                        let motionset = bar_motionset(recipe.format)
                            .ok_or(Error::Invalid("new BAR recipe format"))?;
                        let observer_cell = std::cell::RefCell::new(&mut *observer);
                        create_bar_to_new_file(&input_path, motionset, &[], &|| {
                            !(observer_cell.borrow_mut())(BuildEvent {
                                phase: "creating-overlay-archive",
                                completed: 0,
                                total: 1,
                            })
                        })?;
                    }
                    let path = rebuild_archive_recipe_file(
                        None,
                        &input_path,
                        recipe,
                        content,
                        workspace,
                        &mut archive_sequence,
                        observer,
                    )?;
                    std::fs::remove_file(input_path)?;
                    path
                }
                OverlayContent::OriginalArchive { source, recipe } => {
                    let originals = inputs
                        .originals
                        .ok_or_else(|| Error::Unsupported("original source overlay".into()))?;
                    let size = originals.original_asset_size(source)?;
                    if size == 0 || size > MAX_OVERLAY_BYTES {
                        return Err(Error::Invalid("data overlay size limit"));
                    }
                    let input_path = workspace.join(format!("overlay-{index}-original.bin"));
                    let bytes = originals.read_original_asset(source, observer)?;
                    if bytes.len() as u64 != size {
                        return Err(Error::Changed);
                    }
                    let mut input = File::create_new(&input_path)?;
                    input.write_all(&bytes)?;
                    input.sync_all()?;
                    drop(input);
                    let path = rebuild_archive_recipe_file(
                        Some(originals),
                        &input_path,
                        recipe,
                        content,
                        workspace,
                        &mut archive_sequence,
                        observer,
                    )?;
                    std::fs::remove_file(input_path)?;
                    path
                }
            };
            let size = std::fs::metadata(&path)?.len();
            if size == 0 || size > MAX_OVERLAY_BYTES {
                return Err(Error::Invalid("data overlay size limit"));
            }
            overlay_total = overlay_total
                .checked_add(size)
                .ok_or(Error::Invalid("data overlay size limit"))?;
            if overlay_total > MAX_TOTAL_OVERLAY_BYTES {
                return Err(Error::Invalid("data overlay size limit"));
            }
            let digest = io::hash(&path, observer)?;
            prepared_overlays.push(PreparedOverlay {
                destination: overlay.destination.clone(),
                path,
                size,
                digest,
            });
        }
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
            plugins: prepared_plugins,
            overlays: prepared_overlays,
            _overlay_workspace: overlay_workspace,
        })
    }
}

fn decode_archive(archive: &[u8]) -> Result<Vec<u8>> {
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

fn supported_game(game: &str) -> Result<&'static str> {
    match game {
        GAME => Ok(GAME),
        RECOM_GAME => Ok(RECOM_GAME),
        KH2_GAME => Ok(KH2_GAME),
        BBS_GAME => Ok(BBS_GAME),
        DDD_GAME => Ok(DDD_GAME),
        _ => Err(Error::Unsupported(format!(
            "LuaBackend is not configured for {game}"
        ))),
    }
}

fn runtime_game(game: &str) -> Result<&'static str> {
    match supported_game(game)? {
        GAME => Ok("kh1"),
        RECOM_GAME => Ok("recom"),
        KH2_GAME => Ok("kh2"),
        BBS_GAME => Ok("bbs"),
        DDD_GAME => Ok("kh3d"),
        _ => unreachable!("supported_game returns only known games"),
    }
}

fn normalized_panacea_path(path: &Path) -> Result<&str> {
    let path = path
        .to_str()
        .ok_or(Error::Invalid("non-Unicode Panacea mod path"))?;
    let path = path.strip_prefix("\\\\?\\").unwrap_or(path);
    if path.contains(['\r', '\n']) {
        return Err(Error::Invalid("invalid Panacea mod path"));
    }
    Ok(path)
}

fn panacea_configuration_for(root: &Path, mod_root: &Path) -> Result<Vec<u8>> {
    let root = io::root(root)?;
    let settings = io::file(&root, Path::new(PANACEA_SETTINGS))?;
    let metadata = std::fs::metadata(&settings)?;
    if metadata.len() == 0 || metadata.len() > 64 * 1024 {
        return Err(Error::Invalid("Panacea settings size limit"));
    }
    let text = std::fs::read_to_string(settings)
        .map_err(|_| Error::Invalid("Panacea settings must be UTF-8 text"))?;
    let path = normalized_panacea_path(mod_root)?;
    let mut replacements = 0_usize;
    let mut output = String::with_capacity(text.len().saturating_add(path.len()));
    for line in text.split_inclusive('\n') {
        let ending = if line.ends_with("\r\n") {
            "\r\n"
        } else if line.ends_with('\n') {
            "\n"
        } else {
            ""
        };
        let body = line.strip_suffix(ending).unwrap_or(line);
        if body
            .split_once('=')
            .is_some_and(|(key, _)| key.trim() == "mod_path")
        {
            replacements += 1;
            output.push_str("mod_path=");
            output.push_str(path);
            output.push_str(ending);
        } else {
            output.push_str(line);
        }
    }
    if replacements != 1 {
        return Err(Error::Runtime(
            "Panacea settings must contain exactly one mod_path entry before profile data can be activated."
                .into(),
        ));
    }
    Ok(output.into_bytes())
}

fn new_panacea_configuration_for(mod_root: &Path) -> Result<Vec<u8>> {
    let path = normalized_panacea_path(mod_root)?;
    Ok(format!(
        "# Managed by Moogle Workshop. Restored by its transaction journal.\nmod_path={path}\n"
    )
    .into_bytes())
}

fn configuration(root: &Path, game: &str) -> Result<String> {
    let selected = runtime_game(game)?;
    let root = io::root(root)?;
    let path = root.join(SCRIPT_DIR);
    let path = path
        .to_str()
        .ok_or(Error::Invalid("non-Unicode script path"))?;
    let path = path.strip_prefix("\\\\?\\").unwrap_or(path);
    let script_path = toml::Value::String(path.into()).to_string();
    let mut text =
        String::from("# Managed by Moogle Workshop. Restored by its transaction journal.\n");
    for (key, exe, docs) in [
        (
            "kh1",
            "KINGDOM HEARTS FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX",
        ),
        (
            "kh2",
            "KINGDOM HEARTS II FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX",
        ),
        (
            "recom",
            "KINGDOM HEARTS Re_Chain of Memories.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX",
        ),
        (
            "bbs",
            "KINGDOM HEARTS Birth by Sleep FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX",
        ),
        (
            "kh3d",
            "KINGDOM HEARTS Dream Drop Distance.exe",
            "KINGDOM HEARTS HD 2.8 Final Chapter Prologue",
        ),
    ] {
        text.push_str(&format!(
            "\n[{key}]\nexe = \"{exe}\"\ngame_docs = \"{docs}\"\n"
        ));
        if key == selected {
            text.push_str(&format!(
                "scripts = [{{ path = {script_path}, relative = false }}]\n"
            ));
        } else {
            text.push_str("scripts = []\n");
        }
    }
    Ok(text)
}

fn literal(text: &str) -> String {
    let mut equals = String::new();
    while text.contains(&format!("]{equals}]")) {
        equals.push('=');
    }
    // Initial newline is deliberately discarded by Lua's long-string grammar.
    format!("[{equals}[\n{text}]{equals}]")
}

fn dispatcher(sources: &[(String, String)]) -> String {
    let mut lua = String::from(
        "-- Moogle Workshop profile: low priority first, high priority last.\nlocal host = _G\nlocal scripts = {}\nlocal stopped = false\nlocal function stop(name, reason)\n  stopped = true\n  ConsolePrint('Moogle Workshop: Lua profile stopped: '..name..': '..tostring(reason)..'. Restart the game before retrying.', 3)\nend\nlocal function call(script, name)\n  local fn = rawget(script.env, name)\n  if type(fn) == 'function' then\n    local ok, err = pcall(fn)\n    if not ok then stop(script.name, err) end\n  end\nend\n",
    );
    for (name, source) in sources {
        lua.push_str(&format!(
            "scripts[#scripts+1] = {{ name = {}, source = {} }}\n",
            literal(name),
            literal(source)
        ));
    }
    lua.push_str("function _OnInit()\n  for _, script in ipairs(scripts) do\n    local env = setmetatable({ LUA_NAME = script.name }, { __index = host })\n    env._G = env\n    script.env = env\n    local fn, err = load(script.source, '@'..script.name, 't', env)\n    if not fn then stop(script.name, err); return end\n    local ok, reason = pcall(fn)\n    if not ok then stop(script.name, reason); return end\n    call(script, '_OnInit')\n    if stopped then return end\n  end\nend\nfunction _OnFrame()\n  if stopped then return end\n  for _, script in ipairs(scripts) do\n    call(script, '_OnFrame')\n    if stopped then return end\n  end\nend\n");
    lua
}

struct SourceBytes {
    bytes: Vec<u8>,
    limit: usize,
}

const PROFILE_CACHE_MARKER: &str = "manifest-v1.txt";
const PROFILE_CACHE_CONTENT: &str = "content";

enum CacheSource<'a> {
    Bytes(&'a [u8]),
    Overlay(&'a PreparedOverlay),
}

struct CacheEntry<'a> {
    relative: String,
    size: u64,
    digest: Digest,
    source: CacheSource<'a>,
}

fn cache_relative(destination: &str) -> Result<String> {
    let destination = destination.replace('\\', "/");
    let value = destination
        .strip_prefix(&format!("{PANACEA_MOD_DIR}/"))
        .ok_or(Error::Invalid("profile cache destination"))?;
    if value.is_empty()
        || value.len() > 4_096
        || value.split('/').any(|component| {
            component.is_empty()
                || component == "."
                || component == ".."
                || component.len() > 255
                || component.contains(':')
                || component.chars().any(char::is_control)
        })
    {
        return Err(Error::Invalid("profile cache destination"));
    }
    Ok(value.to_owned())
}

fn cache_entries(files: &BackendFiles) -> Result<Vec<CacheEntry<'_>>> {
    let mut entries = Vec::with_capacity(files.plugins.len() + files.overlays.len());
    for (destination, bytes) in &files.plugins {
        entries.push(CacheEntry {
            relative: cache_relative(destination)?,
            size: bytes.len() as u64,
            digest: Digest::new(Sha256::digest(bytes).into()),
            source: CacheSource::Bytes(bytes),
        });
    }
    for overlay in &files.overlays {
        entries.push(CacheEntry {
            relative: cache_relative(&overlay.destination)?,
            size: overlay.size,
            digest: overlay.digest,
            source: CacheSource::Overlay(overlay),
        });
    }
    entries.sort_by(|left, right| left.relative.cmp(&right.relative));
    if entries
        .windows(2)
        .any(|pair| pair[0].relative.eq_ignore_ascii_case(&pair[1].relative))
    {
        return Err(Error::Invalid("duplicate profile cache destination"));
    }
    Ok(entries)
}

fn cache_manifest(selection: Digest, entries: &[CacheEntry<'_>]) -> Vec<u8> {
    let mut manifest = format!("moogle-profile-cache-v1\nselection={selection}\n");
    for entry in entries {
        manifest.push_str(&format!(
            "{}\t{}\t{}\n",
            entry.digest, entry.size, entry.relative
        ));
    }
    manifest.into_bytes()
}

fn ensure_cache_node(path: &Path, directory: bool) -> Result<std::fs::Metadata> {
    let metadata = std::fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(Error::Invalid("profile cache contains a reparse point"));
        }
    }
    if metadata.file_type().is_symlink()
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(Error::Invalid("profile cache contains an unexpected node"));
    }
    Ok(metadata)
}

fn validate_profile_cache(
    directory: &Path,
    manifest: &[u8],
    entries: &[CacheEntry<'_>],
    observer: &mut Observer<'_>,
) -> Result<PathBuf> {
    ensure_cache_node(directory, true)?;
    let marker = directory.join(PROFILE_CACHE_MARKER);
    let marker_metadata = ensure_cache_node(&marker, false)?;
    if marker_metadata.len() != manifest.len() as u64 || std::fs::read(&marker)? != manifest {
        return Err(Error::Changed);
    }
    let content = directory.join(PROFILE_CACHE_CONTENT);
    ensure_cache_node(&content, true)?;
    let mut pending = vec![content.clone()];
    let mut found = 0_usize;
    while let Some(current) = pending.pop() {
        for child in std::fs::read_dir(current)? {
            let child = child?;
            let metadata = std::fs::symlink_metadata(child.path())?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if metadata.file_attributes() & 0x400 != 0 {
                    return Err(Error::Invalid("profile cache contains a reparse point"));
                }
            }
            if metadata.file_type().is_symlink() {
                return Err(Error::Invalid("profile cache contains a link"));
            }
            if metadata.is_dir() {
                pending.push(child.path());
                continue;
            }
            if !metadata.is_file() {
                return Err(Error::Invalid("profile cache contains an unexpected node"));
            }
            found = found
                .checked_add(1)
                .ok_or(Error::Invalid("profile cache entry limit"))?;
            if found > entries.len() {
                return Err(Error::Changed);
            }
        }
    }
    if found != entries.len() {
        return Err(Error::Changed);
    }
    for entry in entries {
        let path = content.join(Path::new(&entry.relative));
        let metadata = ensure_cache_node(&path, false)?;
        if metadata.len() != entry.size || io::hash(&path, observer)? != entry.digest {
            return Err(Error::Changed);
        }
    }
    io::root(&content)
}

/// Revalidates an immutable profile cache before reusing a committed selection.
/// Missing caches return `false` so the caller can rebuild from verified packages;
/// malformed or changed caches fail closed.
pub fn verify_profile_cache(
    cache_root: &Path,
    selection: Digest,
    observer: &mut Observer<'_>,
) -> Result<bool> {
    let cache_root = match std::fs::symlink_metadata(cache_root) {
        Ok(_) => io::root(cache_root)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    let directory = cache_root.join(selection.to_string());
    match std::fs::symlink_metadata(&directory) {
        Ok(_) => ensure_cache_node(&directory, true)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    let marker = directory.join(PROFILE_CACHE_MARKER);
    let marker_metadata = ensure_cache_node(&marker, false)?;
    if marker_metadata.len() == 0 || marker_metadata.len() > 16 * 1024 * 1024 {
        return Err(Error::Invalid("profile cache manifest size limit"));
    }
    let manifest = std::fs::read_to_string(marker)
        .map_err(|_| Error::Invalid("profile cache manifest must be UTF-8"))?;
    let mut lines = manifest.lines();
    if lines.next() != Some("moogle-profile-cache-v1")
        || lines.next() != Some(format!("selection={selection}").as_str())
    {
        return Err(Error::Changed);
    }
    let mut records = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let mut fields = line.splitn(3, '\t');
        let digest = fields
            .next()
            .and_then(|value| value.parse::<Digest>().ok())
            .ok_or(Error::Invalid("profile cache manifest digest"))?;
        let size = fields
            .next()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or(Error::Invalid("profile cache manifest size"))?;
        let relative = fields
            .next()
            .ok_or(Error::Invalid("profile cache manifest path"))?;
        let relative = cache_relative(&format!("{PANACEA_MOD_DIR}/{relative}"))?;
        records.push((relative, size, digest));
        if records.len() > MAX_OVERLAYS.saturating_add(MAX_PLUGINS) {
            return Err(Error::Invalid("profile cache entry limit"));
        }
    }
    if records.is_empty() {
        return Err(Error::Changed);
    }
    records.sort_by(|left, right| left.0.cmp(&right.0));
    if records
        .windows(2)
        .any(|pair| pair[0].0.eq_ignore_ascii_case(&pair[1].0))
    {
        return Err(Error::Invalid("duplicate profile cache destination"));
    }
    let content = directory.join(PROFILE_CACHE_CONTENT);
    ensure_cache_node(&content, true)?;
    let mut pending = vec![content.clone()];
    let mut found = 0_usize;
    while let Some(current) = pending.pop() {
        for child in std::fs::read_dir(current)? {
            let child = child?;
            let metadata = std::fs::symlink_metadata(child.path())?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if metadata.file_attributes() & 0x400 != 0 {
                    return Err(Error::Invalid("profile cache contains a reparse point"));
                }
            }
            if metadata.file_type().is_symlink() {
                return Err(Error::Invalid("profile cache contains a link"));
            }
            if metadata.is_dir() {
                pending.push(child.path());
            } else if metadata.is_file() {
                found = found
                    .checked_add(1)
                    .ok_or(Error::Invalid("profile cache entry limit"))?;
            } else {
                return Err(Error::Invalid("profile cache contains an unexpected node"));
            }
        }
    }
    if found != records.len() {
        return Err(Error::Changed);
    }
    let total = records.len() as u64;
    for (index, (relative, size, digest)) in records.iter().enumerate() {
        check(observer, "verifying-profile-cache", index as u64, total)?;
        let path = content.join(Path::new(relative));
        let metadata = ensure_cache_node(&path, false)?;
        if metadata.len() != *size || io::hash(&path, observer)? != *digest {
            return Err(Error::Changed);
        }
    }
    check(observer, "verifying-profile-cache", total, total)?;
    Ok(true)
}

fn publish_profile_cache(
    cache_root: &Path,
    installation_root: &Path,
    selection: Digest,
    files: &BackendFiles,
    observer: &mut Observer<'_>,
) -> Result<PathBuf> {
    std::fs::create_dir_all(cache_root)?;
    let cache_root = io::root(cache_root)?;
    let installation_root = io::root(installation_root)?;
    if cache_root.starts_with(&installation_root) || installation_root.starts_with(&cache_root) {
        return Err(Error::Invalid(
            "profile cache must be outside the game installation",
        ));
    }
    let entries = cache_entries(files)?;
    let manifest = cache_manifest(selection, &entries);
    let destination = cache_root.join(selection.to_string());
    match std::fs::symlink_metadata(&destination) {
        Ok(_) => return validate_profile_cache(&destination, &manifest, &entries, observer),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    let temporary = tempfile::Builder::new()
        .prefix("profile-")
        .tempdir_in(&cache_root)?;
    let content = temporary.path().join(PROFILE_CACHE_CONTENT);
    std::fs::create_dir(&content)?;
    let total = entries.len() as u64;
    for (index, entry) in entries.iter().enumerate() {
        check(observer, "caching-profile", index as u64, total)?;
        let path = content.join(Path::new(&entry.relative));
        let parent = path
            .parent()
            .ok_or(Error::Invalid("profile cache destination"))?;
        std::fs::create_dir_all(parent)?;
        let mut output = File::create_new(&path)?;
        match &entry.source {
            CacheSource::Bytes(bytes) => output.write_all(bytes)?,
            CacheSource::Overlay(overlay) => copy_verified_file(
                &overlay.path,
                overlay.size,
                overlay.digest,
                &mut output,
                observer,
            )?,
        }
        output.sync_all()?;
    }
    let marker = temporary.path().join(PROFILE_CACHE_MARKER);
    let mut marker_file = File::create_new(marker)?;
    marker_file.write_all(&manifest)?;
    marker_file.sync_all()?;
    drop(marker_file);
    check(observer, "caching-profile", total, total)?;
    match std::fs::rename(temporary.path(), &destination) {
        Ok(()) => std::mem::forget(temporary),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            drop(temporary);
            return validate_profile_cache(&destination, &manifest, &entries, observer);
        }
        Err(error) => return Err(error.into()),
    }
    validate_profile_cache(&destination, &manifest, &entries, observer)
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

impl PreparedPcHdBuild {
    /// Adds the approved runtime content to the SAME transaction as asset
    /// containers. Called only after restoring previously owned files.
    pub fn with_lua_backend(
        self,
        files: BackendFiles,
        reviewed: &LoaderState,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        self.with_lua_backend_and_overlays(files, reviewed, &NoOverlayContent, observer)
    }

    pub fn with_lua_backend_and_overlays(
        self,
        files: BackendFiles,
        reviewed: &LoaderState,
        _content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        self.with_lua_backend_payload(files, reviewed, None, observer)
    }

    /// Publishes immutable Panacea profile data outside the game installation
    /// and transactionally switches only the runtime configuration. Cache
    /// creation is atomic and inactive until the settings transaction commits.
    pub fn with_cached_lua_backend_and_overlays(
        self,
        files: BackendFiles,
        reviewed: &LoaderState,
        cache_root: &Path,
        selection: Digest,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        self.with_lua_backend_payload(files, reviewed, Some((cache_root, selection)), observer)
    }

    fn with_lua_backend_payload(
        mut self,
        files: BackendFiles,
        reviewed: &LoaderState,
        profile_cache: Option<(&Path, Digest)>,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        if !matches!(
            self.game,
            GAME | RECOM_GAME | KH2_GAME | BBS_GAME | DDD_GAME
        ) || files.game != self.game
        {
            return Err(Error::Unsupported(
                "LuaBackend configuration does not match the prepared game".into(),
            ));
        }
        if inspect_requirements(
            &self.root,
            &[],
            reviewed.game,
            reviewed.needs_lua,
            &reviewed.plugins,
            &reviewed.overlays,
            observer,
        )? != reviewed.after_owned_restore()
        {
            return Err(Error::Changed);
        }
        self.lua_review = Some(reviewed.clone());
        if reviewed.game != files.game
            || reviewed.needs_lua != !files.dispatcher.is_empty()
            || reviewed.plugins
                != files
                    .plugins
                    .iter()
                    .map(|(destination, _)| destination.clone())
                    .collect::<Vec<_>>()
            || reviewed.overlays
                != files
                    .overlays
                    .iter()
                    .map(|overlay| overlay.destination.clone())
                    .collect::<Vec<_>>()
            || (reviewed.needs_lua
                && reviewed.reuses_existing_runtime()
                && !reviewed.has_lua_backend())
        {
            return Err(Error::Changed);
        }
        let installs_panacea = reviewed.requires_panacea_install();
        let installs_standalone = !reviewed.reuses_existing_runtime() && !installs_panacea;
        if files.dll.is_some() != installs_standalone
            || installs_panacea != !files.panacea.is_empty()
        {
            return Err(Error::Changed);
        }
        let cached_mod_root = if reviewed.needs_panacea() {
            profile_cache
                .map(|(cache_root, selection)| {
                    publish_profile_cache(cache_root, &self.root, selection, &files, observer)
                })
                .transpose()?
        } else {
            None
        };
        let installation_mod_root = self.root.join(PANACEA_MOD_DIR);
        let mod_root = cached_mod_root.as_deref().unwrap_or(&installation_mod_root);
        let mut staged: Vec<(String, Vec<u8>)> = Vec::new();
        if let Some(dll) = files.dll {
            staged.push(("DBGHELP.dll".into(), dll));
        }
        staged.extend(files.panacea);
        if reviewed.needs_lua {
            staged.push(("LuaBackend.toml".into(), files.config));
            staged.push((".moogle-lua-kh1/profile.lua".into(), files.dispatcher));
        }
        if reviewed.needs_panacea() {
            staged.push((
                PANACEA_SETTINGS.into(),
                if installs_panacea {
                    new_panacea_configuration_for(mod_root)?
                } else {
                    panacea_configuration_for(&self.root, mod_root)?
                },
            ));
            if cached_mod_root.is_none() {
                staged.extend(files.plugins.clone());
            }
        }
        let total = staged.len() as u64;
        for (index, (destination, bytes)) in staged.into_iter().enumerate() {
            check(observer, "staging-lua", index as u64, total)?;
            let staged_path = relative(format!("lua-{index}.bin"));
            let mut file = File::create_new(self.build.staging_root.join(staged_path.as_path()))?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            self.build.changes.push(StagedChange {
                destination: relative(&destination),
                staged_path,
                new_digest: Digest::new(Sha256::digest(bytes).into()),
                original_digest: reviewed
                    .originals
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(&destination))
                    .and_then(|(_, digest)| *digest),
            });
        }
        let overlay_total = files.overlays.len() as u64;
        for (index, overlay) in files
            .overlays
            .into_iter()
            .filter(|_| cached_mod_root.is_none())
            .enumerate()
        {
            check(
                observer,
                "staging-panacea-overlays",
                index as u64,
                overlay_total,
            )?;
            let staged_path = relative(format!("overlay-{index}.bin"));
            let mut file = File::create_new(self.build.staging_root.join(staged_path.as_path()))?;
            copy_verified_file(
                &overlay.path,
                overlay.size,
                overlay.digest,
                &mut file,
                observer,
            )?;
            file.sync_all()?;
            self.build.changes.push(StagedChange {
                destination: relative(&overlay.destination),
                staged_path,
                new_digest: overlay.digest,
                original_digest: reviewed
                    .originals
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(&overlay.destination))
                    .and_then(|(_, digest)| *digest),
            });
        }
        self.validate(&self.build, observer)?;
        Ok(self)
    }
}

fn copy_verified_file(
    path: &Path,
    size: u64,
    digest: Digest,
    output: &mut dyn Write,
    observer: &mut Observer<'_>,
) -> Result<()> {
    let mut writer = PayloadWriter {
        file: output,
        expected: size,
        written: 0,
        hash: Sha256::new(),
        observer,
    };
    std::io::copy(&mut File::open(path)?, &mut writer)?;
    if writer.written != writer.expected || Digest::new(writer.hash.finalize().into()) != digest {
        return Err(Error::Changed);
    }
    Ok(())
}

struct NoOverlayContent;
impl ContentProvider for NoOverlayContent {
    fn copy_to(
        &self,
        _: &ContentRef,
        _: &mut dyn Write,
    ) -> std::result::Result<(), moogle_adapter_api::AdapterError> {
        Err(moogle_adapter_api::AdapterError::Other(
            "overlay content provider is unavailable".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_adapter_api::AdapterError;
    use moogle_domain::{ModId, PatchOperation, VirtualPath};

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
        let (assets, scripts, plugins) = partition(&plan, GAME).unwrap();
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
            assert!(partition(&plan, GAME).is_err());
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
        let (assets, scripts, plugins) = partition(&plan, GAME).unwrap();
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
        let (assets, scripts, plugins) = partition(&plan, KH2_GAME).unwrap();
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
        let (_, _, nested_plugins) = partition(&nested, GAME).unwrap();
        assert_eq!(
            nested_plugins[0].destination,
            ".moogle-panacea/kh1/dll/modules/plugin.dll"
        );

        for target in ["dll/plugin.bin", "dlls/.dll"] {
            let plan = PatchPlan::new(
                InstallationId::new(),
                vec![plugin_operation(target, "bad-plugin", &low)],
            )
            .unwrap();
            assert!(partition(&plan, GAME).is_err());
        }
    }

    #[test]
    fn partition_accepts_bounded_plugin_companion_files() {
        let config = b"enabled=true\n";
        let plan = PatchPlan::new(
            InstallationId::new(),
            vec![plugin_operation("dll/Plugin.CFG", "plugin-config", config)],
        )
        .unwrap();
        let (assets, scripts, plugins) = partition(&plan, KH2_GAME).unwrap();
        assert!(assets.operations().is_empty());
        assert!(scripts.is_empty());
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].kind, PluginFileKind::Companion);
        assert_eq!(plugins[0].destination, ".moogle-panacea/kh2/dll/plugin.cfg");

        let prepared = BackendFiles::prepare_existing(
            tempfile::tempdir().unwrap().path(),
            KH2_GAME,
            &[],
            &plugins,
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
        let (_, _, plugins) = partition(&plan, GAME).unwrap();
        let clean = TempDir::new().unwrap();
        let clean_review =
            inspect_installation(clean.path(), &[], GAME, false, &plugins, &mut |_| true).unwrap();
        assert!(clean_review.requires_panacea_install());
        assert!(!clean_review.reuses_existing_runtime());
        assert!(clean_review.replacement_files().is_empty());

        let installed = TempDir::new().unwrap();
        write_panacea(installed.path());
        let reviewed =
            inspect_installation(installed.path(), &[], GAME, false, &plugins, &mut |_| true)
                .unwrap();
        assert!(reviewed.reuses_existing_runtime());
        assert_eq!(reviewed.replacement_files(), [PANACEA_SETTINGS]);
        assert!(
            inspect_installation(installed.path(), &[], GAME, true, &[], &mut |_| true)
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
        let (_, _, plugins) = partition(&plan, GAME).unwrap();
        assert!(
            BackendFiles::prepare_existing(
                dir.path(),
                GAME,
                &[],
                &plugins,
                &Bytes(b"not a DLL".to_vec()),
                &mut |_| true,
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
        let (_, _, wrong_plugins) = partition(&wrong_plan, GAME).unwrap();
        assert!(
            BackendFiles::prepare_existing(
                dir.path(),
                GAME,
                &[],
                &wrong_plugins,
                &Bytes(wrong_arch),
                &mut |_| true,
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
        let (_, _, plugins) = partition(&plan, GAME).unwrap();
        assert!(
            inspect_installation(dir.path(), &[], GAME, false, &plugins, &mut |_| true).is_err()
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
        let (_, _, plugins) = partition(&plan, GAME).unwrap();
        assert!(
            inspect_installation(dir.path(), &[], GAME, false, &plugins, &mut |_| true)
                .unwrap_err()
                .to_string()
                .contains("exactly one mod_path")
        );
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
            (GAME, "kh1"),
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
        std::fs::write(dir.path().join("DBGHELP.dll"), b"another loader").unwrap();
        let reviewed =
            inspect_installation(dir.path(), &[], GAME, true, &[], &mut |_| true).unwrap();
        assert_eq!(reviewed.replacement_files(), vec!["DBGHELP.dll"]);
        assert_eq!(
            std::fs::read(dir.path().join("DBGHELP.dll")).unwrap(),
            b"another loader"
        );
    }

    #[test]
    fn existing_panacea_and_lua_backend_are_hashed_for_reuse() {
        let dir = TempDir::new().unwrap();
        write_existing_runtime(dir.path());
        std::fs::write(dir.path().join("LuaBackend.toml"), b"previous config").unwrap();
        let first = inspect_installation(dir.path(), &[], GAME, true, &[], &mut |_| true).unwrap();
        assert!(first.reuses_existing_runtime());
        assert_eq!(first.runtime_identity().len(), 3);
        assert_eq!(first.replacement_files(), ["LuaBackend.toml"]);
        std::fs::write(
            dir.path().join(PANACEA_SETTINGS),
            "mod_path=C:\\different-mods\n",
        )
        .unwrap();
        let second = inspect_installation(dir.path(), &[], GAME, true, &[], &mut |_| true).unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn partial_or_malformed_existing_runtime_fails_closed() {
        for name in [PANACEA_SETTINGS, PANACEA_LUA_BACKEND] {
            let dir = TempDir::new().unwrap();
            std::fs::write(dir.path().join(name), b"present").unwrap();
            assert!(inspect_installation(dir.path(), &[], GAME, true, &[], &mut |_| true).is_err());
        }
        let dir = TempDir::new().unwrap();
        write_existing_runtime(dir.path());
        std::fs::write(dir.path().join(PANACEA_SETTINGS), b"enable_cache=True\n").unwrap();
        assert!(inspect_installation(dir.path(), &[], GAME, true, &[], &mut |_| true).is_err());
    }
}
