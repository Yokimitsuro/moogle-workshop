use moogle_domain::Digest;
use moogle_external_tools::khmelonmix as tool;
use moogle_installation_pc::validate_product_root;
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::{InstallMode, PRODUCT, Result};

pub(super) const COLLECTION_EXECUTABLE: &str = "Image/melon/MelonMix.exe";
pub(super) const COLLECTION_ROMS_MARKER: &str = "Image/melon/roms/DELETE_ME";
pub(super) const COLLECTION_LAUNCHER_BACKUP: &str = "KINGDOM HEARTS HD 1.5+2.5 Launcher backup.exe";
pub(super) const ASSETS_DIRECTORY: &str = "assets";

fn collection_root(root: &Path) -> Result<PathBuf> {
    let report = validate_product_root(PRODUCT, root).map_err(|error| error.to_string())?;
    if !report.is_valid() {
        return Err("The KINGDOM HEARTS HD 1.5+2.5 installation is not valid".into());
    }
    Ok(report.root)
}

pub(super) fn image_root(root: &Path) -> Result<PathBuf> {
    let image = collection_root(root)?.join("Image");
    let metadata = std::fs::symlink_metadata(&image).map_err(|error| error.to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("The collection Image directory is not a regular directory".into());
    }
    image.canonicalize().map_err(|error| error.to_string())
}

pub(super) fn regular_directory(root: &Path) -> Result<PathBuf> {
    let metadata = std::fs::symlink_metadata(root).map_err(|error| error.to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("The selected installation folder must be a regular directory".into());
    }
    root.canonicalize().map_err(|error| error.to_string())
}

pub(super) fn installation_root(mode: InstallMode, root: &Path) -> Result<PathBuf> {
    match mode {
        InstallMode::Collection => collection_root(root),
        InstallMode::Standalone => regular_directory(root),
    }
}

pub(super) fn executable_relative(mode: InstallMode) -> &'static str {
    match mode {
        InstallMode::Collection => COLLECTION_EXECUTABLE,
        InstallMode::Standalone => tool::EXECUTABLE_NAME,
    }
}

pub(super) fn assets_relative(mode: InstallMode) -> &'static str {
    match mode {
        InstallMode::Collection => "Image/melon/assets",
        InstallMode::Standalone => ASSETS_DIRECTORY,
    }
}

pub(super) fn tool_executable(mode: InstallMode, root: &Path) -> Result<PathBuf> {
    let relative = executable_relative(mode);
    let directory = root.join(Path::new(relative).parent().unwrap_or(Path::new("")));
    match std::fs::symlink_metadata(&directory) {
        Ok(metadata) if !metadata.is_dir() || metadata.file_type().is_symlink() => {
            return Err("The KHMelonMix directory is not a regular directory".into());
        }
        Ok(_) => (),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
        Err(error) => return Err(error.to_string()),
    }
    let executable = root.join(relative);
    if executable.try_exists().map_err(|error| error.to_string())? {
        let canonical = executable
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if !canonical.starts_with(root) {
            return Err("The KHMelonMix executable resolves outside its installation".into());
        }
    }
    Ok(executable)
}

pub(super) fn digest_file(path: &Path, maximum: u64) -> Result<Digest> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > maximum {
        return Err(format!("Unsafe or oversized file: {}", path.display()));
    }
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut total = 0_u64;
    loop {
        let count = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        total = total
            .checked_add(count as u64)
            .ok_or("File size overflow")?;
        if total > maximum {
            return Err(format!("Oversized file: {}", path.display()));
        }
        hasher.update(&buffer[..count]);
    }
    Ok(Digest::new(hasher.finalize().into()))
}

pub(super) fn standalone_tool_path(path: &Path) -> bool {
    [
        tool::EXECUTABLE_NAME,
        tool::COLLECTION_LAUNCHER_NAME,
        "MelonMix_GameSelector.bat",
        "MelonMix_KHDays.bat",
        "MelonMix_KHDays.ico",
        "MelonMix_KHReCoded.bat",
        "MelonMix_KHReCoded.ico",
        "roms/DELETE_ME",
    ]
    .iter()
    .any(|candidate| path == Path::new(candidate))
}
