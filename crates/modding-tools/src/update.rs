//! What a tool keeps when it is updated.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::error::ToolError;
use crate::record::{InstalledTool, sha256};

const SETTINGS: [&str; 8] = [
    ".cfg", ".conf", ".config", ".ini", ".json", ".toml", ".xml", ".yml",
];

struct Update {
    before: BTreeMap<String, String>,
    now: BTreeMap<String, String>,
}

/// Moves to the new version the files that the tool or the player made, and the ones that they
/// changed when the new version does not have them. The settings that they changed are kept too.
///
/// It can be repeated when it is interrupted.
pub(crate) fn keep_own_files(
    before: &InstalledTool,
    before_files: &Path,
    now: &InstalledTool,
    now_files: &Path,
) -> Result<(), ToolError> {
    let lowercase = |tool: &InstalledTool| {
        let files = tool.files.iter();
        files
            .map(|(path, digest)| (path.to_lowercase(), digest.clone()))
            .collect()
    };
    let update = Update {
        before: lowercase(before),
        now: lowercase(now),
    };
    update.folder(before_files, now_files, "")
}

impl Update {
    fn folder(&self, from: &Path, to: &Path, prefix: &str) -> Result<(), ToolError> {
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let target = to.join(entry.file_name());
            let path = format!("{prefix}{}", entry.file_name().to_string_lossy()).to_lowercase();
            if kind.is_dir() {
                let inside = format!("{path}/");
                if !target.exists() && !self.knows(&inside) {
                    // All of it was made by the tool, and it can be very big.
                    fs::rename(entry.path(), target)?;
                } else {
                    self.folder(&entry.path(), &target, &inside)?;
                }
            } else if kind.is_file() && self.is_kept(&entry.path(), &path)? {
                fs::create_dir_all(to)?;
                fs::rename(entry.path(), target)?;
            }
        }
        Ok(())
    }

    fn knows(&self, folder: &str) -> bool {
        let mut files = self.before.keys().chain(self.now.keys());
        files.any(|path| path.starts_with(folder))
    }

    fn is_kept(&self, file: &Path, path: &str) -> Result<bool, ToolError> {
        let is_changed = |before: &String| Ok::<_, ToolError>(sha256(file)? != *before);
        let is_settings = SETTINGS.iter().any(|end| path.ends_with(end));
        match (self.before.get(path), self.now.contains_key(path)) {
            (None, in_now) => Ok(!in_now || is_settings),
            (Some(before), false) => is_changed(before),
            (Some(before), true) => Ok(is_settings && is_changed(before)?),
        }
    }
}
