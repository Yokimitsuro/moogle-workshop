//! The names that the files have in the folder of the game.
//!
//! The games are for Windows, where `Sora.png` and `SORA.PNG` are the same file. In Linux they
//! are two, and a mod would leave its file next to the one of the game.

use moogle_domain::InstallPath;
use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

pub(crate) struct GameNames<'a> {
    root: &'a Path,
    folders: HashMap<PathBuf, Folder>,
}

/// The names of a folder, by the same name in small letters.
type Folder = HashMap<String, Vec<String>>;

impl<'a> GameNames<'a> {
    pub(crate) fn new(root: &'a Path) -> Self {
        Self {
            root,
            folders: HashMap::new(),
        }
    }

    /// The path with the capital letters of the game. The names that the game does not have stay
    /// as they are, and the next files use them too.
    pub(crate) fn find(&mut self, path: &InstallPath) -> Result<InstallPath> {
        let mut found = PathBuf::new();
        for name in path.as_path() {
            let name = name.to_str().ok_or(Error::Invalid("a file name"))?;
            if !self.folders.contains_key(&found) {
                let folder = read_folder(&self.root.join(&found))?;
                self.folders.insert(found.clone(), folder);
            }
            let folder = self.folders.entry(found.clone()).or_default();
            let same = folder.entry(name.to_ascii_lowercase()).or_default();
            if same.is_empty() {
                same.push(name.to_owned());
            }
            // Linux can have both. Then it is the one with the same letters.
            let is_there = same.iter().any(|other| other == name);
            found.push(if is_there { name } else { &same[0] });
        }
        InstallPath::new(found).map_err(|_| Error::Invalid("a file name"))
    }
}

fn read_folder(path: &Path) -> Result<Folder> {
    let entries = match fs::read_dir(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Folder::new()),
        entries => entries?,
    };
    let mut folder = Folder::new();
    for entry in entries {
        // A mod cannot have a name that is not text.
        if let Ok(name) = entry?.file_name().into_string() {
            let same = folder.entry(name.to_ascii_lowercase()).or_default();
            same.push(name);
        }
    }
    for same in folder.values_mut() {
        same.sort();
    }
    Ok(folder)
}
