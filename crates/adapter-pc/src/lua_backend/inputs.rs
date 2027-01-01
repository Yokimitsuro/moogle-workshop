//! Scripts, their modules, plugins and loose files that a profile needs.

use moogle_domain::{ContentRef, Digest};
use std::path::Path;

use super::overlays::Overlay;
use crate::adapter::OriginalAssetProvider;

pub(super) const MAX_SCRIPTS: usize = 128;
pub(super) const MAX_TOTAL_SOURCE: u64 = 4 * 1024 * 1024;
pub(super) const MAX_MODULES: usize = 512;
pub(super) const MAX_PLUGINS: usize = 64;
pub(super) const MAX_PLUGIN_BYTES: u64 = 64 * 1024 * 1024;
pub(super) const MAX_TOTAL_PLUGIN_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Script {
    pub target: String,
    pub content: ContentRef,
}

/// A file of `scripts/io_packages`, which a script loads with `require`.
#[derive(Debug, Clone)]
pub struct Module {
    pub target: String,
    pub destination: String,
    pub content: ContentRef,
    pub(super) kind: ModuleKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ModuleKind {
    Dll,
    Lua,
    /// Usually a license.
    Text,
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
    pub(super) modules: &'a [Module],
    pub(super) plugins: &'a [Plugin],
    pub(super) overlays: &'a [Overlay],
    pub(super) originals: Option<&'a dyn OriginalAssetProvider>,
    pub(super) profile_cache: Option<(&'a Path, Digest)>,
}

impl<'a> BackendInputs<'a> {
    pub fn new(scripts: &'a [Script], plugins: &'a [Plugin], overlays: &'a [Overlay]) -> Self {
        Self {
            scripts,
            modules: &[],
            plugins,
            overlays,
            originals: None,
            profile_cache: None,
        }
    }

    pub fn with_modules(mut self, modules: &'a [Module]) -> Self {
        self.modules = modules;
        self
    }

    /// Only LuaBackend can load the scripts and their modules.
    pub fn needs_lua(&self) -> bool {
        !(self.scripts.is_empty() && self.modules.is_empty())
    }

    /// Keeps the plugins and the loose files outside the game, in a folder for each `key`.
    /// Different files need a different key.
    pub fn with_profile_cache(mut self, cache_root: &'a Path, key: Digest) -> Self {
        self.profile_cache = Some((cache_root, key));
        self
    }

    pub fn with_originals(mut self, originals: &'a dyn OriginalAssetProvider) -> Self {
        self.originals = Some(originals);
        self
    }
}
