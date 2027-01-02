//! Optional Panacea and LuaBackend, which load Lua scripts, plugins and loose files.
//! A valid copy that is already installed is used as it is.

mod backend_files;
mod configuration;
mod files;
#[cfg(test)]
pub(crate) mod fixture;
mod inputs;
mod inspect;
mod install;
mod loader;
mod overlays;
mod partition;
mod plugin_file;
mod profile_cache;
mod sources;
#[cfg(test)]
mod tests;

pub use backend_files::BackendFiles;
pub use files::{
    ARCHIVE_SHA256, ARCHIVE_SIZE, DOWNLOAD, LUA_RUNTIME, OTHER_LOADER, OWNED_FILES,
    PANACEA_MOD_DIR, PANACEA_RUNTIME, SCRIPT_DIR, VERSION, WINE_OVERRIDES, is_managed_install_path,
    managed_originals, shared_file,
};
pub use inputs::{BackendInputs, Module, Plugin, Script};
pub use inspect::inspect_installation;
pub use loader::{LoaderState, RuntimeCode};
pub use overlays::Overlay;
pub(crate) use overlays::{
    OverlayContent, archive_overlay, original_archive_overlay, original_list_patch_overlay,
    original_overlay, overlay,
};
pub use partition::{Partition, partition};
pub use plugin_file::PluginFile;
pub use profile_cache::{
    forget_profile_caches, keep_active_profile_caches, prune_profile_caches, verify_profile_cache,
};
