//! Takes the scripts and the plugins out of a plan. The rest are changes to the game files.

use moogle_domain::{AssetTarget, ContentRef, PatchAction, PatchPlan, VirtualPath};
use std::collections::BTreeMap;

use super::configuration::runtime_game;
use super::files::PANACEA_MOD_DIR;
use super::inputs::{
    MAX_PLUGIN_BYTES, MAX_PLUGINS, MAX_SCRIPTS, MAX_TOTAL_PLUGIN_BYTES, MAX_TOTAL_SOURCE, Plugin,
    PluginFileKind, Script,
};
use crate::error::{Error, Result};

const MAX_PLUGIN_COMPANION_BYTES: u64 = 4 * 1024 * 1024;

/// If two mods have the same file, the one with the highest priority is used.
pub fn partition(plan: &PatchPlan, game: &str) -> Result<(PatchPlan, Vec<Script>, Vec<Plugin>)> {
    let runtime_game = runtime_game(game)?;
    let mut assets = Vec::new();
    let mut optional_assets = Vec::new();
    let mut scripts = Ordered::default();
    let mut plugins = Ordered::default();
    for (order, operation) in plan.operations().iter().enumerate() {
        let Some((path, file)) = CodeFile::find(&operation.target) else {
            if plan.target_is_optional(order) {
                optional_assets.push(assets.len());
            }
            assets.push(operation.clone());
            continue;
        };
        let (PatchAction::Replace(content) | PatchAction::Add(content)) = &operation.action else {
            return Err(Error::Unsupported(path.to_string()));
        };
        match file {
            CodeFile::Script(name) => {
                let script = script(path, &name, content)?;
                scripts.insert(name, order, script);
            }
            CodeFile::Plugin(name) => {
                let plugin = plugin(path, &name, content, runtime_game)?;
                plugins.insert(name, order, plugin);
            }
        }
    }
    let scripts = scripts.into_vec();
    let size = |content: &ContentRef| content.size;
    if scripts.len() > MAX_SCRIPTS
        || scripts
            .iter()
            .map(|script| size(&script.content))
            .sum::<u64>()
            > MAX_TOTAL_SOURCE
    {
        return Err(Error::Invalid("Lua profile exceeds script limits"));
    }
    let plugins = plugins.into_vec();
    if plugins.len() > MAX_PLUGINS
        || plugins
            .iter()
            .map(|plugin| size(&plugin.content))
            .sum::<u64>()
            > MAX_TOTAL_PLUGIN_BYTES
    {
        return Err(Error::Invalid("native plugin profile exceeds limits"));
    }
    let assets = PatchPlan::new_with_optional_targets(plan.installation(), assets, optional_assets)
        .map_err(|_| Error::Invalid("asset plan size"))?;
    Ok((assets, scripts, plugins))
}

/// Keeps the last file with each name, in the order of the plan.
struct Ordered<T>(BTreeMap<String, (usize, T)>);

impl<T> Default for Ordered<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T> Ordered<T> {
    fn insert(&mut self, name: String, order: usize, value: T) {
        self.0.insert(name, (order, value));
    }

    fn into_vec(self) -> Vec<T> {
        let mut values = self.0.into_values().collect::<Vec<_>>();
        values.sort_by_key(|(order, _)| *order);
        values.into_iter().map(|(_, value)| value).collect()
    }
}

/// Its name in the folder of the mod, in lowercase.
enum CodeFile {
    Script(String),
    Plugin(String),
}

impl CodeFile {
    fn find(target: &AssetTarget) -> Option<(&VirtualPath, Self)> {
        let AssetTarget::Path(path) = target else {
            return None;
        };
        let lower = path.as_str().to_ascii_lowercase();
        let file = match lower.split_once('/')? {
            ("scripts", name) => Self::Script(name.to_owned()),
            ("dlls" | "dll", name) => Self::Plugin(name.to_owned()),
            _ => return None,
        };
        Some((path, file))
    }
}

fn script(path: &VirtualPath, name: &str, content: &ContentRef) -> Result<Script> {
    if name.contains('/')
        || !name.ends_with(".lua")
        || content.size == 0
        || content.size > moogle_lua_runtime::MAX_SOURCE_BYTES as u64
    {
        return Err(Error::Unsupported(path.to_string()));
    }
    Ok(Script {
        target: path.to_string(),
        content: content.clone(),
    })
}

fn plugin(
    path: &VirtualPath,
    name: &str,
    content: &ContentRef,
    runtime_game: &str,
) -> Result<Plugin> {
    let unsupported = || Error::Unsupported(path.to_string());
    let file = name.rsplit('/').next().unwrap_or_default();
    let (stem, extension) = file.rsplit_once('.').ok_or_else(unsupported)?;
    let (kind, size_limit) = match extension {
        "dll" => (PluginFileKind::Dll, MAX_PLUGIN_BYTES),
        "cfg" | "ini" | "json" | "toml" | "txt" => {
            (PluginFileKind::Companion, MAX_PLUGIN_COMPANION_BYTES)
        }
        _ => return Err(unsupported()),
    };
    let is_safe = name.len() <= 4_096
        && name.split('/').all(|component| {
            !component.is_empty()
                && !component.starts_with('.')
                && component.len() <= 255
                && !component.contains(':')
        });
    if !is_safe || stem.is_empty() || content.size == 0 || content.size > size_limit {
        return Err(unsupported());
    }
    Ok(Plugin {
        target: path.to_string(),
        destination: format!("{PANACEA_MOD_DIR}/{runtime_game}/dll/{name}"),
        content: content.clone(),
        kind,
    })
}
