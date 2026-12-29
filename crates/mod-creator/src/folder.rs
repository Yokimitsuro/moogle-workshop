//! Lists the files of a folder.

use std::fs::{self, Metadata};
use std::path::Path;
use std::time::SystemTime;

use crate::Progress;
use crate::error::{Error, Result};

const MAX_DEPTH: usize = 32;
/// A whole game has almost 90 000 files.
const MAX_FILES: usize = 500_000;
/// Files that the system or the browser leaves in every folder.
const SYSTEM_FILES: [&str; 3] = ["thumbs.db", "desktop.ini", "__macosx"];

pub(crate) struct FolderFile {
    /// Path inside the folder, with forward slashes.
    pub(crate) path: String,
    /// Zero when it cannot be used: it is empty, a link, or its name is not text.
    pub(crate) size: u64,
    pub(crate) modified: Option<SystemTime>,
}

/// All the files, in order. The hidden ones are not listed.
pub(crate) fn list(root: &Path, progress: Progress<'_>) -> Result<Vec<FolderFile>> {
    if !root.is_absolute() || !root.is_dir() {
        return Err(Error::NoFolder);
    }
    let mut files = Vec::new();
    add_folder(root, "", 0, &mut files, progress)?;
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(files)
}

fn add_folder(
    root: &Path,
    folder: &str,
    depth: usize,
    files: &mut Vec<FolderFile>,
    progress: Progress<'_>,
) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(Error::TooManyFiles);
    }
    let unreadable = |error| Error::Unreadable(folder.to_owned(), error);
    for entry in fs::read_dir(root.join(folder)).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || SYSTEM_FILES.contains(&name.to_ascii_lowercase().as_str()) {
            continue;
        }
        let path = format!("{folder}{name}");
        let kind = entry.file_type().map_err(unreadable)?;
        if kind.is_dir() {
            add_folder(root, &format!("{path}/"), depth + 1, files, progress)?;
            continue;
        }
        if files.len() == MAX_FILES {
            return Err(Error::TooManyFiles);
        }
        let is_usable = kind.is_file() && entry.file_name().to_str().is_some();
        let metadata = entry.metadata().ok().filter(|_| is_usable);
        files.push(FolderFile {
            path,
            size: metadata.as_ref().map_or(0, Metadata::len),
            modified: metadata.and_then(|metadata| metadata.modified().ok()),
        });
        if !progress("reviewing", files.len() as u64, 0) {
            return Err(Error::Cancelled);
        }
    }
    Ok(())
}
