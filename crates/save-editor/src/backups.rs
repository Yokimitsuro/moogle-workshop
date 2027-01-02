//! Keeps what a file had before each change, to be able to go back.

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::io::{Read as _, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;
use zip::ZipArchive;
use zip::write::{SimpleFileOptions, ZipWriter};

use crate::error::{At as _, EditError, Result};

/// How many copies of each file stay.
const MOST: usize = 10;
const COPY: &str = "zip";
const NOTE: &str = "json";

/// The folder of the application with the copies.
#[derive(Debug, Clone)]
pub struct Backups(PathBuf);

/// What changed after a copy.
#[derive(Debug, Serialize, Deserialize)]
struct Note {
    /// The file or folder that the player chose.
    chosen: PathBuf,
    /// Each file, and what it has after the change.
    files: Vec<(PathBuf, String)>,
}

pub(crate) fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn explain(error: impl std::fmt::Display) -> EditError {
    EditError::Copy(error.to_string())
}

/// The new file takes the place of the old one only when it is complete.
pub(crate) fn write(path: &Path, data: &[u8]) -> Result<()> {
    // A link stays, and the file that it goes to is the one that changes.
    let is_link = path.symlink_metadata().is_ok_and(|info| info.is_symlink());
    let linked = is_link.then(|| path.canonicalize().ok()).flatten();
    let path = linked.as_deref().unwrap_or(path);
    let folder = path.parent().unwrap_or(path);
    let publish = || {
        let mut file = NamedTempFile::new_in(folder)?;
        file.write_all(data)?;
        file.as_file().sync_all()?;
        if let Ok(old) = fs::metadata(path) {
            file.as_file().set_permissions(old.permissions())?;
        }
        file.persist(path).map_err(|error| error.error)?;
        Ok(())
    };
    publish().at(path)
}

/// Every file gets what is new, or all of them stay as they were.
fn write_all(files: &[(PathBuf, Vec<u8>)]) -> Result<()> {
    let change = |path: &Path, data: &[u8]| {
        let before = fs::read(path).at(path)?;
        write(path, data).map(|()| before)
    };
    let mut done = Vec::new();
    for (path, data) in files {
        match change(path, data) {
            Ok(before) => done.push((path, before)),
            Err(error) => {
                for (path, before) in done {
                    let _ = write(path, &before);
                }
                return Err(error);
            }
        }
    }
    Ok(())
}

impl Backups {
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.0
    }

    /// The name helps the person who opens the folder. The code makes it different for each place.
    fn folder_of(&self, chosen: &Path) -> PathBuf {
        let name = chosen.file_stem().unwrap_or_default().to_string_lossy();
        let code = hash(chosen.to_string_lossy().as_bytes());
        self.0.join(format!("{name} {}", &code[..8]))
    }

    /// The numbers of the copies of a file, from the oldest one.
    fn copies(folder: &Path) -> Vec<u32> {
        let files = fs::read_dir(folder).into_iter().flatten().flatten();
        let numbers = files.filter_map(|file| {
            let path = file.path();
            let is_note = path.extension().is_some_and(|end| end == NOTE);
            is_note.then(|| path.file_stem()?.to_str()?.parse().ok())?
        });
        let mut numbers: Vec<u32> = numbers.collect();
        numbers.sort_unstable();
        numbers
    }

    /// Keeps the files as they are and then writes the new ones.
    pub(crate) fn replace(&self, chosen: &Path, files: &[(PathBuf, Vec<u8>)]) -> Result<()> {
        let folder = self.folder_of(chosen);
        fs::create_dir_all(&folder).at(&folder)?;
        let copies = Self::copies(&folder);
        let next = copies.last().map_or(1, |last| last + 1);
        let path = |number: u32, end: &str| folder.join(format!("{number}.{end}"));
        let before = keep(&path(next, COPY), files)?;
        let note = Note {
            chosen: chosen.to_owned(),
            files: files
                .iter()
                .map(|(path, data)| (path.clone(), hash(data)))
                .collect(),
        };
        let note = serde_json::to_vec_pretty(&note).map_err(explain)?;
        write(&path(next, NOTE), &note)?;
        if let Err(error) = write_all(files) {
            // Nothing changed, so the change of before is the one that can be undone.
            let mut files = files.iter().zip(&before);
            if files.all(|((path, _), before)| has(path, before)) {
                let _ = fs::remove_file(path(next, NOTE));
                let _ = fs::remove_file(path(next, COPY));
            }
            return Err(error);
        }
        for old in copies.iter().rev().skip(MOST - 1) {
            // A copy that stays does no harm.
            let _ = fs::remove_file(path(*old, NOTE));
            let _ = fs::remove_file(path(*old, COPY));
        }
        Ok(())
    }

    fn last(&self, chosen: &Path) -> Option<(PathBuf, Note)> {
        let folder = self.folder_of(chosen);
        let note = folder.join(format!("{}.{NOTE}", Self::copies(&folder).last()?));
        let text = fs::read(&note).ok()?;
        let content: Note = serde_json::from_slice(&text).ok()?;
        (content.chosen == chosen).then_some((note, content))
    }

    #[must_use]
    pub fn can_undo(&self, chosen: &Path) -> bool {
        self.last(chosen).is_some_and(|(_, note)| is_same(&note))
    }

    /// Puts back what was there before the last change. Nothing changes when the game has saved
    /// again, because that would be lost.
    pub fn undo(&self, chosen: &Path) -> Result<()> {
        let (note_path, note) = self.last(chosen).ok_or(EditError::NothingToUndo)?;
        if !is_same(&note) {
            return Err(EditError::ChangedLater);
        }
        let copy = note_path.with_extension(COPY);
        let mut archive = ZipArchive::new(File::open(&copy).at(&copy)?).map_err(explain)?;
        let mut files = Vec::new();
        for (index, (path, _)) in note.files.iter().enumerate() {
            let mut data = Vec::new();
            // Reading it to the end also checks it.
            let mut file = archive.by_index(index).map_err(explain)?;
            file.read_to_end(&mut data).map_err(explain)?;
            files.push((path.clone(), data));
        }
        write_all(&files)?;
        fs::remove_file(&note_path).at(&note_path)?;
        let _ = fs::remove_file(copy);
        Ok(())
    }
}

fn has(path: &Path, content: &str) -> bool {
    fs::read(path).is_ok_and(|data| hash(&data) == content)
}

fn is_same(note: &Note) -> bool {
    note.files.iter().all(|(path, after)| has(path, after))
}

/// Keeps the files of now, in the same order, and says what each one has.
fn keep(copy: &Path, files: &[(PathBuf, Vec<u8>)]) -> Result<Vec<String>> {
    let mut before = Vec::new();
    let mut archive = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (index, (path, _)) in files.iter().enumerate() {
        let data = fs::read(path).at(path)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        // Two of them can have the same name in different folders.
        let name = if files.len() == 1 {
            name.into_owned()
        } else {
            format!("{index} {name}")
        };
        archive
            .start_file(name, SimpleFileOptions::default())
            .map_err(explain)?;
        archive.write_all(&data).map_err(explain)?;
        before.push(hash(&data));
    }
    let data = archive.finish().map_err(explain)?.into_inner();
    write(copy, &data).map(|()| before)
}
