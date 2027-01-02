//! Takes the scripts, their modules, the plugins and the videos out of a plan. The rest are changes
//! to the packages of the game.

use moogle_domain::{AssetTarget, ContentRef, PatchAction, PatchOperation, PatchPlan, VirtualPath};
use std::collections::BTreeMap;

use super::configuration::runtime_game;
use super::files::{MODULE_DIR, PANACEA_MOD_DIR, is_module_path, is_safe_name};
use super::inputs::{
    MAX_MODULES, MAX_PLUGIN_BYTES, MAX_PLUGINS, MAX_SCRIPTS, MAX_TOTAL_PLUGIN_BYTES,
    MAX_TOTAL_SOURCE, Module, ModuleKind, Plugin, Script,
};
use super::plugin_file::PluginFile;
use crate::error::{Error, Result};
use crate::videos::video_path;

const MAX_MODULE_TEXT_BYTES: u64 = 4 * 1024 * 1024;

/// A plan without the files that run code and the videos.
pub struct Partition {
    /// The data of the plugins is also here.
    pub assets: PatchPlan,
    pub scripts: Vec<Script>,
    pub modules: Vec<Module>,
    pub plugins: Vec<Plugin>,
    /// Each one with its name in the mod.
    pub videos: Vec<(String, ContentRef)>,
}

/// If two mods have the same file, the one with the highest priority is used.
pub fn partition(plan: &PatchPlan, game: &str) -> Result<Partition> {
    let runtime_game = runtime_game(game)?;
    let mut assets = Vec::new();
    let mut optional_assets = Vec::new();
    let mut scripts = Ordered::default();
    let mut modules = Ordered::default();
    let mut plugins = Ordered::default();
    let mut videos = Ordered::default();
    for (order, operation) in plan.operations().iter().enumerate() {
        if let AssetTarget::Path(path) = &operation.target
            && let Some(name) = video_path(game, path.as_str())
        {
            let (PatchAction::Replace(content) | PatchAction::Add(content)) = &operation.action
            else {
                return Err(Error::Unsupported(path.to_string()));
            };
            videos.insert(name.to_ascii_lowercase(), order, (name, content.clone()));
            continue;
        }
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
            CodeFile::Module(name) => {
                let module = module(path, &name, content)?;
                modules.insert(name, order, module);
            }
            CodeFile::Plugin(name) => match plugin_file(path, &name, content)? {
                PluginFile::Data => assets.push(PatchOperation {
                    target: plugin_data(path, &name)?,
                    ..operation.clone()
                }),
                kind => {
                    let plugin = Plugin {
                        target: path.to_string(),
                        destination: format!("{PANACEA_MOD_DIR}/{runtime_game}/dll/{name}"),
                        content: content.clone(),
                        kind,
                    };
                    plugins.insert(name, order, plugin);
                }
            },
        }
    }
    let scripts = scripts.into_vec();
    let sizes = scripts.iter().map(|script| script.content.size);
    if scripts.len() > MAX_SCRIPTS || sizes.sum::<u64>() > MAX_TOTAL_SOURCE {
        return Err(Error::Invalid("Lua profile exceeds script limits"));
    }
    let modules = modules.into_vec();
    let sizes = modules.iter().map(|module| module.content.size);
    if modules.len() > MAX_MODULES || sizes.sum::<u64>() > MAX_TOTAL_PLUGIN_BYTES {
        return Err(Error::Invalid("Lua profile exceeds module limits"));
    }
    let plugins = plugins.into_vec();
    let sizes = plugins.iter().map(|plugin| plugin.content.size);
    if plugins.len() > MAX_PLUGINS || sizes.sum::<u64>() > MAX_TOTAL_PLUGIN_BYTES {
        return Err(Error::Invalid("native plugin profile exceeds limits"));
    }
    let assets = PatchPlan::new_with_optional_targets(plan.installation(), assets, optional_assets)
        .map_err(|_| Error::Invalid("asset plan size"))?;
    Ok(Partition {
        assets,
        scripts,
        modules,
        plugins,
        videos: videos.into_vec(),
    })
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
    Module(String),
    Plugin(String),
}

impl CodeFile {
    fn find(target: &AssetTarget) -> Option<(&VirtualPath, Self)> {
        let AssetTarget::Path(path) = target else {
            return None;
        };
        let lower = path.as_str().to_ascii_lowercase();
        let file = match lower.split_once('/')? {
            ("scripts", name) => match name.strip_prefix("io_packages/") {
                Some(name) => Self::Module(name.to_owned()),
                None => Self::Script(name.to_owned()),
            },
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

/// `require` finds DLLs and Lua files, also in folders: `require "socket.core"`. The scripts open the
/// JSON files on their own.
fn module(path: &VirtualPath, name: &str, content: &ContentRef) -> Result<Module> {
    let (kind, size_limit) = if name.ends_with(".dll") {
        (ModuleKind::Dll, MAX_PLUGIN_BYTES)
    } else if name.ends_with(".txt") || name.ends_with(".json") {
        (ModuleKind::Text, MAX_MODULE_TEXT_BYTES)
    } else {
        (ModuleKind::Lua, moogle_lua_runtime::MAX_SOURCE_BYTES as u64)
    };
    // The same name, with its capital letters.
    let name = &path.as_str()[path.as_str().len() - name.len()..];
    let destination = format!("{MODULE_DIR}/{name}");
    if !is_visible(name)
        || !is_module_path(&destination)
        || content.size == 0
        || content.size > size_limit
    {
        return Err(Error::Unsupported(path.to_string()));
    }
    Ok(Module {
        target: path.to_string(),
        destination,
        content: content.clone(),
        kind,
    })
}

fn plugin_file(path: &VirtualPath, name: &str, content: &ContentRef) -> Result<PluginFile> {
    PluginFile::of(name)
        .filter(|kind| (1..=kind.max_size()).contains(&content.size))
        .filter(|_| is_visible(name) && is_safe_name(name))
        .ok_or_else(|| Error::Unsupported(path.to_string()))
}

/// The plugin looks for its data in the same folder, whatever name the mod gives to it.
fn plugin_data(path: &VirtualPath, name: &str) -> Result<AssetTarget> {
    VirtualPath::new(format!("dll/{name}"))
        .map(AssetTarget::Path)
        .map_err(|_| Error::Unsupported(path.to_string()))
}

/// No part of the name starts with a dot.
fn is_visible(name: &str) -> bool {
    !name.split('/').any(|component| component.starts_with('.'))
}
