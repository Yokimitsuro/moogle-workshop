//! Makes the folder of a mod, and checks the ones that already exist.

use moogle_adapter_api::{ContentProvider, Observer, in_parallel};
use moogle_product_catalog::is_days_mod_folder;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::plan::ModFolder;
use super::record::{RECORD, Record};
use crate::error::{Error, Result};
use crate::files::{has_folder, hash, node, write_new};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
    Missing,
    /// It has the files of the mod and nothing else.
    Ready,
    /// It has an older version of the mod, or some files are missing. It can be deleted.
    Old,
}

/// The names of the folders that this application made in `parent`.
pub(super) fn our_folders(parent: &Path) -> Result<Vec<String>> {
    if !has_folder(parent)? {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in std::fs::read_dir(parent)? {
        let entry = entry?;
        if let Ok(name) = entry.file_name().into_string()
            && is_days_mod_folder(&name)
            && has_folder(&entry.path()).unwrap_or(false)
        {
            names.push(name);
        }
    }
    names.sort_unstable();
    Ok(names)
}

/// Looks at every file of a folder. If the player changed one of them, it is an error.
pub(super) fn inspect(
    folder: &Path,
    wanted: Option<&ModFolder>,
    observer: &mut Observer<'_>,
) -> Result<State> {
    if !has_folder(folder)? {
        return Ok(State::Missing);
    }
    let edited = || Error::Edited(shown(folder));
    let record = Record::read(folder).ok_or_else(edited)?;
    let found = files_of(folder).map_err(|error| match error {
        Error::Invalid(_) => edited(),
        other => other,
    })?;
    let is_ours = in_parallel(
        &found,
        "verifying-mods",
        observer,
        |path, observer| -> Result<_> {
            let Some((digest, size)) = record.files.get(path) else {
                return Ok(false);
            };
            let file = folder.join(path);
            Ok(node(&file, false)?.len() == *size && hash(&file, observer)? == *digest)
        },
    )?;
    if is_ours.contains(&false) {
        return Err(edited());
    }
    let is_complete = found.len() == record.files.len();
    let is_wanted = wanted.is_some_and(|wanted| Record::of(wanted) == record);
    Ok(if is_complete && is_wanted {
        State::Ready
    } else {
        State::Old
    })
}

/// Whether nothing of the player would be lost.
pub(super) fn discardable(folder: &Path) -> Result<bool> {
    match inspect(folder, None, &mut |_| true) {
        Ok(_) => Ok(true),
        Err(Error::Edited(_)) => Ok(false),
        Err(error) => Err(error),
    }
}

/// The last two names, such as `mods/Name`.
fn shown(folder: &Path) -> String {
    let parent = folder.parent().and_then(Path::file_name);
    let names = parent.into_iter().chain(folder.file_name());
    let names = names.map(|name| name.to_string_lossy());
    names.collect::<Vec<_>>().join("/")
}

/// The paths of the files, with forward slashes. Our own list is not one of them.
fn files_of(folder: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    let mut pending = vec![(folder.to_owned(), String::new())];
    while let Some((path, inside)) = pending.pop() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let name = entry.file_name().into_string();
            let name = name.map_err(|_| Error::Invalid("a file name is not text"))?;
            let relative = format!("{inside}{name}");
            if entry.file_type()?.is_dir() {
                node(&entry.path(), true)?;
                pending.push((entry.path(), format!("{relative}/")));
            } else if relative != RECORD {
                node(&entry.path(), false)?;
                files.push(relative);
            }
        }
    }
    Ok(files)
}

/// Writes the folders of some mods inside `parent`.
pub(super) fn build(
    parent: &Path,
    mods: &[&ModFolder],
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<()> {
    let mut folders = BTreeSet::new();
    let mut files = Vec::new();
    for one in mods {
        let folder = parent.join(&one.name);
        folders.insert(folder.clone());
        for (path, source) in &one.files {
            let path = folder.join(path.split('/').collect::<PathBuf>());
            folders.extend(path.parent().map(Path::to_owned));
            files.push((path, source));
        }
    }
    for folder in folders {
        std::fs::create_dir_all(folder)?;
    }
    in_parallel(
        &files,
        "preparing-mods",
        observer,
        |(path, source), observer| write_new(content, source, path, observer),
    )?;
    for one in mods {
        Record::of(one).write(&parent.join(&one.name))?;
    }
    Ok(())
}
