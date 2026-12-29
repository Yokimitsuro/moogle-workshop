//! The `mod.ini` of a mod of 358/2 Days: `key = value` lines.

use super::text::{clean, decode};
use crate::manifest::LegacyManifest;

pub(super) const MAX_BYTES: u64 = 256 * 1024;

/// Uses what the author wrote. The rest stays as it was.
pub(super) fn describe(manifest: &mut LegacyManifest, bytes: &[u8]) {
    for line in decode(bytes).lines().map(str::trim) {
        let Some((key, value)) = line.split_once('=').filter(|_| !line.starts_with('#')) else {
            continue;
        };
        match key.trim() {
            "name" => {
                if let Some(name) = clean(value, 64) {
                    manifest.title = name;
                }
            }
            "author" => manifest.original_author = clean(value, 256),
            "description" => manifest.description = clean(value, 4096),
            _ => (),
        }
    }
}
