//! The parts of a mod that the player can turn on. Each one is a folder inside `options`, next to
//! the files of the mod, and its name is the name of the option.

use moogle_domain::VirtualPath;
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::details::readable;
use crate::error::{Error, Result};
use crate::folder::FolderFile;
use crate::mod_folder::{MAX_NAME, folder_name, rename};
use crate::review::OptionReview;

pub(crate) const OPTIONS: &str = "options";
/// The files of the options that were removed. The hidden folders are not part of the mod.
const REMOVED: &str = ".removed-options";
/// More than anyone would read in a profile.
const MAX_OPTIONS: usize = 100;

/// An option before its files are placed.
pub(crate) struct OptionFolder {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Path inside the folder of the person, with a slash at the end.
    pub(crate) path: String,
    pub(crate) files: Vec<FolderFile>,
}

/// Makes the folder for the files of a new option. If it was already there, it stays as it is.
pub fn add_option(root: &Path, name: &str) -> Result<OptionReview> {
    if !root.is_absolute() || !root.is_dir() {
        return Err(Error::NoFolder);
    }
    if name.trim().is_empty() {
        return Err(Error::OptionName(String::new()));
    }
    let name = folder_name(name);
    let folder = root.join(OPTIONS).join(&name);
    fs::create_dir_all(&folder)?;
    Ok(OptionReview::new(name, folder))
}

/// Removes an option. Its files are work of the person, so they are moved to another folder, which is
/// returned. Without files, its folder is deleted.
pub fn remove_option(root: &Path, name: &str) -> Result<Option<PathBuf>> {
    if !root.is_absolute() || !root.is_dir() {
        return Err(Error::NoFolder);
    }
    let Some(parent) = options_folder(root)? else {
        return Ok(None);
    };
    // Only the folders that are really there, so the name cannot lead to another place.
    let options = root.join(parent);
    if !folders(&options)?.iter().any(|option| option == name) {
        return Ok(None);
    }
    let folder = options.join(name);
    if !has_files(&folder)? {
        fs::remove_dir_all(&folder)?;
        return Ok(None);
    }
    let removed = root.join(REMOVED);
    fs::create_dir_all(&removed)?;
    let copies = (2..).map(|number| removed.join(format!("{name} ({number})")));
    let free = std::iter::once(removed.join(name))
        .chain(copies)
        .find(|path| path.symlink_metadata().is_err());
    let free = free.unwrap_or_default();
    rename(&folder, &free)?;
    Ok(Some(free))
}

/// Also the hidden ones.
fn has_files(folder: &Path) -> io::Result<bool> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() || has_files(&entry.path())? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Its name, because it can have capital letters.
fn options_folder(root: &Path) -> Result<Option<String>> {
    let mut folders = folders(root)?.into_iter();
    Ok(folders.find(|name| name.eq_ignore_ascii_case(OPTIONS)))
}

/// Takes the files of the options out of `files`. What is loose in the folder of the options stays,
/// because it is not in any of them.
pub(crate) fn take_options(root: &Path, files: &mut Vec<FolderFile>) -> Result<Vec<OptionFolder>> {
    let Some(parent) = options_folder(root)? else {
        return Ok(Vec::new());
    };
    let mut ids = BTreeSet::new();
    let mut options = Vec::new();
    for name in folders(&root.join(&parent))? {
        if name.chars().count() > MAX_NAME || VirtualPath::new(&*name).is_err() {
            return Err(Error::OptionName(name));
        }
        if options.len() == MAX_OPTIONS {
            return Err(Error::TooManyFiles);
        }
        let path = format!("{parent}/{name}/");
        options.push(OptionFolder {
            id: new_id(&name, &mut ids),
            files: take_folder(&path, files),
            name,
            path,
        });
    }
    Ok(options)
}

/// The folders that are not hidden, in order.
fn folders(root: &Path) -> Result<Vec<String>> {
    let unreadable = |error| Error::Unreadable(OPTIONS.to_owned(), error);
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(unreadable(error)),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(unreadable)?;
        let is_folder = entry.file_type().map_err(unreadable)?.is_dir();
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_folder && !name.starts_with('.') {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// Their paths are now from that folder.
fn take_folder(path: &str, files: &mut Vec<FolderFile>) -> Vec<FolderFile> {
    let (inside, others) = std::mem::take(files)
        .into_iter()
        .partition(|file| file.path.starts_with(path));
    *files = others;
    let mut inside: Vec<FolderFile> = inside;
    for file in &mut inside {
        file.path.drain(..path.len());
    }
    inside
}

/// It comes from the name, so an option is still the same one when others are added.
pub(crate) fn new_id(name: &str, used: &mut BTreeSet<String>) -> String {
    let base = match readable(name) {
        name if name.is_empty() => "option".to_owned(),
        name => name,
    };
    unique(&base, used)
}

/// Adds a number when the name is already in `used`.
pub(crate) fn unique(base: &str, used: &mut BTreeSet<String>) -> String {
    let repeated = (2..).map(|number| format!("{base}-{number}"));
    let id = std::iter::once(base.to_owned())
        .chain(repeated)
        .find(|id| !used.contains(id))
        .unwrap_or_default();
    used.insert(id.clone());
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_option_has_its_own_identifier() {
        let mut used = BTreeSet::new();
        let ids = ["Azul", "azul!", "ロクサス", "リク", "Voces: español"]
            .map(|name| new_id(name, &mut used));
        assert_eq!(
            ids,
            ["azul", "azul-2", "option", "option-2", "voces-espa-ol"]
        );
    }
}
