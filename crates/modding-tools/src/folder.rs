//! The folder with the installed tools. Each one has a folder of its own, with its record, its
//! picture, and its files in `files`.
//!
//! The folder of a tool only changes its name, so it is never left with half of the files.
//! `.old-` is the version before an update that has not finished, and `.removed-` is a tool that
//! was being deleted.

use std::fs;
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tempfile::TempDir;

use crate::error::ToolError;
use crate::record::InstalledTool;
use crate::update::keep_own_files;

const RECORD: &str = "tool.json";
const PICTURE: &str = "icon.png";
const FILES: &str = "files";
const NEW: &str = ".new-";
pub(crate) const OLD: &str = ".old-";
pub(crate) const REMOVED: &str = ".removed-";
/// A folder of a job that did not finish.
const ABANDONED: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone)]
pub struct ToolFolder {
    root: PathBuf,
}

impl ToolFolder {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn name_of(repository: &str) -> Result<String, ToolError> {
        folder_name(repository)
    }

    /// All the tools, by name. A folder without a record that can be read is left out.
    pub fn installed(&self) -> Result<Vec<InstalledTool>, ToolError> {
        let entries = match fs::read_dir(&self.root) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut tools = Vec::new();
        for entry in entries {
            let name = entry?.file_name();
            let folder = name.to_str().filter(|name| !name.starts_with('.'));
            let tool = folder.and_then(|folder| Some((folder, self.read(folder)?)));
            // The folder has the name of its tool.
            let tool = tool.filter(|(folder, tool)| {
                folder_name(&tool.repository).is_ok_and(|name| name == *folder)
            });
            tools.extend(tool.map(|(_, tool)| tool));
        }
        tools.sort_by_cached_key(|tool| (tool.title.to_lowercase(), tool.repository.clone()));
        Ok(tools)
    }

    pub fn find(&self, repository: &str) -> Result<InstalledTool, ToolError> {
        self.read(&folder_name(repository)?)
            .ok_or(ToolError::NotInstalled)
    }

    /// Its files, where it also saves its own.
    pub fn files(&self, repository: &str) -> Result<PathBuf, ToolError> {
        let files = self.root.join(folder_name(repository)?).join(FILES);
        files
            .is_dir()
            .then_some(files)
            .ok_or(ToolError::NotInstalled)
    }

    pub fn picture(&self, repository: &str) -> Option<Vec<u8>> {
        fs::read(self.root.join(folder_name(repository).ok()?).join(PICTURE)).ok()
    }

    /// Where to prepare a tool. It is in the same disk as the others.
    pub fn prepare(&self) -> Result<TempDir, ToolError> {
        fs::create_dir_all(&self.root)?;
        Ok(tempfile::Builder::new()
            .prefix(NEW)
            .tempdir_in(&self.root)?)
    }

    /// Where the files go inside a folder of `prepare`.
    pub fn files_in(prepared: &Path) -> PathBuf {
        prepared.join(FILES)
    }

    /// Where the picture goes, if there is one.
    pub fn picture_in(prepared: &Path) -> PathBuf {
        prepared.join(PICTURE)
    }

    /// Puts a prepared tool in its place. An update keeps the files that the tool or the player
    /// made.
    pub fn install(&self, prepared: TempDir, tool: &InstalledTool) -> Result<(), ToolError> {
        let name = folder_name(&tool.repository)?;
        self.finish_pending(&name)?;
        write(&prepared.path().join(RECORD), &record_bytes(tool)?)?;
        let place = self.root.join(&name);
        let old = self.root.join(format!("{OLD}{name}"));
        if place.exists() {
            rename(&place, &old).map_err(|_| ToolError::InUse(tool.title.clone()))?;
        }
        if let Err(error) = rename(prepared.path(), &place) {
            if old.exists() {
                rename(&old, &place)?;
            }
            return Err(error.into());
        }
        // It has another name now, so there is nothing to delete.
        let _ = prepared.keep();
        self.finish_pending(&name)
    }

    /// Deletes a tool with everything in its folder.
    pub fn remove(&self, repository: &str) -> Result<(), ToolError> {
        let name = folder_name(repository)?;
        self.finish_pending(&name)?;
        let title = self.find(repository)?.title;
        let removed = self.root.join(format!("{REMOVED}{name}"));
        rename(&self.root.join(&name), &removed).map_err(|_| ToolError::InUse(title))?;
        Ok(fs::remove_dir_all(removed)?)
    }

    /// Finishes what was interrupted, for example by closing Windows.
    pub fn recover(&self) -> Result<(), ToolError> {
        let entries = match fs::read_dir(&self.root) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            entries => entries?,
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if let Some(name) = name.strip_prefix(OLD).or(name.strip_prefix(REMOVED)) {
                self.finish_pending(name)?;
            } else if name.starts_with(NEW) && is_abandoned(&entry.path()) {
                fs::remove_dir_all(entry.path())?;
            }
        }
        Ok(())
    }

    fn finish_pending(&self, name: &str) -> Result<(), ToolError> {
        let removed = self.root.join(format!("{REMOVED}{name}"));
        if removed.exists() {
            fs::remove_dir_all(removed)?;
        }
        let old = self.root.join(format!("{OLD}{name}"));
        if !old.exists() {
            return Ok(());
        }
        let place = self.root.join(name);
        if !place.exists() {
            return Ok(rename(&old, &place)?);
        }
        if let (Some(before), Some(now)) = (read_record(&old), read_record(&place)) {
            keep_own_files(&before, &old.join(FILES), &now, &place.join(FILES))?;
        }
        Ok(fs::remove_dir_all(old)?)
    }

    fn read(&self, folder: &str) -> Option<InstalledTool> {
        read_record(&self.root.join(folder))
    }
}

/// Windows does not let a folder change its name while a program inside is open. An antivirus
/// that is looking at the new files only takes a moment.
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = if cfg!(windows) { 10 } else { 1 };
    loop {
        tries -= 1;
        match fs::rename(from, to) {
            Err(error) if tries > 0 && error.kind() == ErrorKind::PermissionDenied => {
                std::thread::sleep(Duration::from_millis(150));
            }
            result => return result,
        }
    }
}

/// A folder for each repository, whatever its capital letters.
fn folder_name(repository: &str) -> Result<String, ToolError> {
    let name = repository
        .split_once('/')
        .filter(|(owner, name)| !owner.contains('.') && !owner.is_empty() && !name.is_empty())
        .map(|(owner, name)| format!("github.{owner}.{name}").to_lowercase());
    name.filter(|name| moogle_domain::is_portable_name(name))
        .ok_or(ToolError::InvalidName)
}

fn read_record(folder: &Path) -> Option<InstalledTool> {
    serde_json::from_slice(&fs::read(folder.join(RECORD)).ok()?).ok()
}

fn record_bytes(tool: &InstalledTool) -> Result<Vec<u8>, ToolError> {
    serde_json::to_vec_pretty(tool).map_err(|error| ToolError::Io(error.into()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), ToolError> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    Ok(file.sync_all()?)
}

fn is_abandoned(folder: &Path) -> bool {
    let modified = fs::metadata(folder).and_then(|metadata| metadata.modified());
    let age = modified.map(|time| SystemTime::now().duration_since(time).unwrap_or_default());
    age.is_ok_and(|age| age > ABANDONED)
}
