//! Only the explicitly approved, pinned standalone runtime can be downloaded.
use super::pinned_download::{self, Spec};
use moogle_adapter_kh1_pc::lua_backend::{ARCHIVE_SHA256, ARCHIVE_SIZE, DOWNLOAD};
use std::path::Path;

pub fn load(cache: &Path, progress: &mut dyn FnMut(u64, u64) -> bool) -> Result<Vec<u8>, String> {
    pinned_download::load(
        &Spec {
            url: DOWNLOAD,
            size: ARCHIVE_SIZE,
            sha256: ARCHIVE_SHA256,
            cache_name: &format!("{ARCHIVE_SHA256}.zip"),
            label: "LuaBackend",
        },
        cache,
        progress,
    )
}
