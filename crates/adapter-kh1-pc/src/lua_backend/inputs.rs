//! Scripts, plugins and loose files that a profile needs.

use moogle_domain::{AssetTarget, ContentRef, Digest, PatchAction, PatchPlan};
use std::collections::BTreeMap;
use std::path::Path;

use super::configuration::runtime_game;
use super::files::PANACEA_MOD_DIR;
use super::overlays::Overlay;
use crate::adapter::OriginalAssetProvider;
use crate::error::{Error, Result};

pub(super) const MAX_SCRIPTS: usize = 128;
pub(super) const MAX_TOTAL_SOURCE: u64 = 4 * 1024 * 1024;
pub(super) const MAX_PLUGINS: usize = 64;
pub(super) const MAX_PLUGIN_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PLUGIN_COMPANION_BYTES: u64 = 4 * 1024 * 1024;
pub(super) const MAX_TOTAL_PLUGIN_BYTES: u64 = 256 * 1024 * 1024;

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
    pub(super) kind: PluginFileKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PluginFileKind {
    Dll,
    Companion,
}

pub struct BackendInputs<'a> {
    pub(super) scripts: &'a [Script],
    pub(super) plugins: &'a [Plugin],
    pub(super) overlays: &'a [Overlay],
    pub(super) originals: Option<&'a dyn OriginalAssetProvider>,
    pub(super) profile_cache: Option<(&'a Path, Digest)>,
}

impl<'a> BackendInputs<'a> {
    pub fn new(scripts: &'a [Script], plugins: &'a [Plugin], overlays: &'a [Overlay]) -> Self {
        Self {
            scripts,
            plugins,
            overlays,
            originals: None,
            profile_cache: None,
        }
    }

    /// Keeps plugins and overlays outside the game, in the folder of `cache_root` for `key`.
    /// The key must change whenever their content does, because the folder is reused.
    pub fn with_profile_cache(mut self, cache_root: &'a Path, key: Digest) -> Self {
        self.profile_cache = Some((cache_root, key));
        self
    }

    pub fn with_originals(mut self, originals: &'a dyn OriginalAssetProvider) -> Self {
        self.originals = Some(originals);
        self
    }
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
