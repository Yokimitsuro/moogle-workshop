//! Optional Panacea and LuaBackend, which load Lua scripts, plugins and loose files.
//! A valid copy that is already installed is used as it is.

mod backend_files;
mod configuration;
mod files;
mod inputs;
mod inspect;
mod install;
mod loader;
mod overlays;
mod profile_cache;
#[cfg(test)]
mod tests;

pub use crate::lua_backend::profile_cache::{prune_profile_caches, verify_profile_cache};
pub use backend_files::BackendFiles;
pub(crate) use backend_files::prepare_plugins;
pub use files::{
    ARCHIVE_SHA256, ARCHIVE_SIZE, DOWNLOAD, OWNED_FILES, PANACEA_MOD_DIR, SCRIPT_DIR, VERSION,
    is_managed_install_path, managed_originals, shared_file,
};
pub use inputs::{BackendInputs, Plugin, Script, partition};
pub use inspect::{inspect_installation, inspect_installation_with_overlays};
pub use loader::{LoaderState, RuntimeCode};
pub use overlays::Overlay;
pub(crate) use overlays::{
    OverlayContent, archive_overlay, check_overlay_sizes, check_overlay_total, in_parallel,
    materialize_overlay, original_archive_overlay, original_list_patch_overlay, original_overlay,
    overlay,
};
