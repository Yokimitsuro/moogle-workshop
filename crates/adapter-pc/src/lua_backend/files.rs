//! Names and places of the files that this module installs.

use moogle_adapter_api::Observer;
use moogle_domain::Digest;
use moogle_transaction::{Inspection, SharedFile};
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use crate::content::PayloadWriter;
use crate::error::{Error, Result};

pub const VERSION: &str = "v1.9.1-hook";
pub const DOWNLOAD: &str =
    "https://github.com/Sirius902/LuaBackend/releases/download/v1.9.1-hook/DBGHELP.zip";
pub const ARCHIVE_SHA256: &str = "61889ff6f7af080d9f65db8c5ded8e3521311999aaa23e2b62d9cf172d818fd0";
pub const ARCHIVE_SIZE: usize = 440843;
const DLL_SIZE: u64 = 935_424;
pub const SCRIPT_DIR: &str = ".moogle-lua-kh1";
/// LuaBackend looks for the modules in this folder, next to the scripts.
pub(super) const MODULE_DIR: &str = ".moogle-lua-kh1/io_packages";
pub const PANACEA_MOD_DIR: &str = ".moogle-panacea";
/// LuaBackend without Panacea. See `RUNTIME_DESTINATION` for the name that Proton needs.
pub const LUA_RUNTIME: &str = if cfg!(target_os = "linux") {
    "DINPUT8.dll"
} else {
    "DBGHELP.dll"
};
pub const PANACEA_RUNTIME: &str = moogle_external_tools::panacea::RUNTIME_DESTINATION;
/// Makes Wine load these files from the game folder instead of its own ones.
pub const WINE_OVERRIDES: &str = "version,dinput8,LuaBackend=n,b";
/// The loader of another program. Two at the same time do not work. `lua54.dll` is not a
/// loader, only a library that some of them leave in the game.
pub const OTHER_LOADER: &str = if cfg!(target_os = "linux") {
    "DBGHELP.dll"
} else {
    "DINPUT8.dll"
};
pub const OWNED_FILES: [&str; 3] = [
    LUA_RUNTIME,
    "LuaBackend.toml",
    ".moogle-lua-kh1/profile.lua",
];
pub(super) const LUA_BACKEND_SETTINGS: &str = "LuaBackend.toml";
pub(super) const PANACEA_SETTINGS: &str = "panacea_settings.txt";
pub(super) const PANACEA_LUA_BACKEND: &str = "LuaBackend.dll";

/// Whether this module installs a file with this path. Recovery uses it, so keep it
/// in step with the paths below.
pub fn is_managed_install_path(path: &str) -> bool {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    if OWNED_FILES
        .iter()
        .copied()
        .chain([PANACEA_SETTINGS, PANACEA_LUA_BACKEND])
        .chain(moogle_external_tools::panacea::destinations())
        .any(|owned| owned.eq_ignore_ascii_case(&path))
        || is_module_path(&path)
    {
        return true;
    }

    let Some(relative) = path.strip_prefix(&format!("{PANACEA_MOD_DIR}/")) else {
        return false;
    };
    let Some((game, file)) = relative.split_once('/') else {
        return false;
    };
    matches!(game, "kh1" | "recom" | "kh2" | "bbs" | "kh3d") && is_safe_name(file)
}

/// Whether this file can be next to the ones that a script loads with `require`.
pub(super) fn is_module_path(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    path.strip_prefix(&format!("{MODULE_DIR}/"))
        .is_some_and(|name| {
            is_safe_name(name)
                && [".dll", ".lua", ".txt"]
                    .iter()
                    .any(|extension| name.ends_with(extension))
        })
}

/// A file that stays inside its folder.
pub(super) fn is_safe_name(name: &str) -> bool {
    name.len() <= 4_096
        && name.split('/').all(|component| {
            !component.is_empty()
                && component != "."
                && component != ".."
                && component.len() <= 255
                && !component.contains(':')
        })
}

/// Files that another mod manager can also use and rewrite each time it starts a game.
/// A different version is normal. Everything else here is only ours.
pub fn shared_file(path: &str) -> Option<SharedFile> {
    if [LUA_BACKEND_SETTINGS, PANACEA_SETTINGS]
        .iter()
        .any(|name| name.eq_ignore_ascii_case(path))
    {
        return Some(SharedFile::Settings);
    }
    [LUA_RUNTIME, PANACEA_LUA_BACKEND]
        .into_iter()
        .chain(moogle_external_tools::panacea::destinations())
        .any(|name| name.eq_ignore_ascii_case(path))
        .then_some(SharedFile::Runtime)
}

/// The installed files with the digest of the ones that they replaced. A file that another
/// program has changed is not ours any more.
pub fn managed_originals(inspection: Inspection) -> Vec<(String, Option<Digest>)> {
    inspection
        .files
        .into_iter()
        .filter(|file| !file.kept)
        .map(|file| {
            (
                file.destination.as_path().to_string_lossy().into_owned(),
                file.original_digest,
            )
        })
        .collect()
}

/// The folder as the game sees it. Proton shows the whole disk as `Z:`.
pub(super) fn path_for_game(path: &Path) -> Result<String> {
    let path = path
        .to_str()
        .ok_or(Error::Invalid("non-Unicode profile path"))?;
    let path = path.strip_prefix("\\\\?\\").unwrap_or(path);
    let is_unix = path.starts_with('/');
    if path.contains(['\r', '\n']) || (is_unix && path.contains('\\')) {
        return Err(Error::Invalid("invalid profile path"));
    }
    Ok(if is_unix {
        format!("Z:{}", path.replace('/', "\\"))
    } else {
        path.to_owned()
    })
}

pub(super) fn copy_verified_file(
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

/// Takes the DLL out of the download, which is always the same file.
pub(super) fn decode_archive(archive: &[u8]) -> Result<Vec<u8>> {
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
    if entry.size() != DLL_SIZE {
        return Err(Error::Invalid("LuaBackend DLL size"));
    }
    let mut dll = Vec::new();
    (&mut entry).take(DLL_SIZE + 1).read_to_end(&mut dll)?;
    if dll.len() as u64 != DLL_SIZE || !dll.starts_with(b"MZ") {
        return Err(Error::Invalid("LuaBackend DLL content"));
    }
    Ok(dll)
}
