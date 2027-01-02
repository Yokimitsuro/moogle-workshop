use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::Manager;

use super::release::{pinned_executable_sha256, pinned_executable_size, tool_version};
use super::{InstallMode, Result};
use crate::system::host::display_path;

const MAX_CONFIG_BYTES: u64 = 128 * 1024;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
    #[serde(default = "schema_version")]
    schema_version: u32,
    #[serde(default)]
    pub(super) rom_directories: BTreeMap<String, String>,
    #[serde(default)]
    pub(super) active_installation: Option<InstallationConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct InstallationConfig {
    pub(super) mode: InstallMode,
    pub(super) root: String,
    #[serde(default = "tool_version")]
    pub(super) version: String,
    #[serde(default = "pinned_executable_size")]
    pub(super) executable_size: u64,
    #[serde(default = "pinned_executable_sha256")]
    pub(super) executable_sha256: String,
    #[serde(default)]
    pub(super) rom_directory: Option<String>,
}

impl Config {
    /// The folder with the ROMs. Older versions saved it in another place.
    pub(super) fn rom_directory(
        &self,
        installation: &InstallationConfig,
        root: &Path,
    ) -> Option<PathBuf> {
        let old = || self.rom_directories.get(&display_path(root));
        let folder = installation.rom_directory.as_ref().or_else(old)?;
        Some(PathBuf::from(folder))
    }
}

const fn schema_version() -> u32 {
    1
}

fn config_path(app: &tauri::AppHandle) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("khmelonmix.json"))
}

pub(super) fn load_config(app: &tauri::AppHandle) -> Result<Config> {
    let path = config_path(app)?;
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Config {
                schema_version: schema_version(),
                ..Config::default()
            });
        }
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_CONFIG_BYTES
    {
        return Err("Invalid KHMelonMix configuration file".into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    File::open(path)
        .map_err(|error| error.to_string())?
        .take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    let config: Config = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if config.schema_version != schema_version() {
        return Err("Unsupported KHMelonMix configuration version".into());
    }
    Ok(config)
}

pub(super) fn save_config(app: &tauri::AppHandle, config: &Config) -> Result<()> {
    let path = config_path(app)?;
    let parent = path.parent().ok_or("Invalid application data path")?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    serde_json::to_writer(&mut temporary, config).map_err(|error| error.to_string())?;
    temporary.flush().map_err(|error| error.to_string())?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    temporary.persist(path).map_err(|error| error.to_string())?;
    Ok(())
}
