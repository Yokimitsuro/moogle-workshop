//! Takes the files of the game out of its PAK files, so that people can edit them.
//!
//! The PAK files are encrypted. The person must have the key, because nobody else can give it.

use moogle_adapter_api::Observer;
use moogle_extraction::{Extracted, save_new};
use moogle_formats_unreal_pak::{Entry, Error as PakError, Key, Pak};
use moogle_parallel::Failure;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{Error, Result};
use crate::games;
use crate::io::check;

/// The PAK files of the game have this in their names. The ones of the mods do not.
const OFFICIAL: &str = "-WindowsNoEditor";

/// The files of a game, already with their key.
pub struct GamePaks {
    paks: Vec<Pak>,
    /// The PAK of each file, and its position inside.
    files: Vec<(usize, usize)>,
}

impl GamePaks {
    /// Reads the lists of files. It fails if the key is not the one of the game.
    pub fn open(game: &str, root: &Path, key: &Key, observer: &mut Observer<'_>) -> Result<Self> {
        let game = games::find(game).ok_or_else(|| Error::Unsupported(game.to_owned()))?;
        let names = official_paks(&root.join(game.paks))?;
        let total = names.len() as u64;
        let mut paks = Vec::with_capacity(names.len());
        for path in &names {
            check(observer, "reading-game", paks.len() as u64, total)?;
            paks.push(Pak::open(path, Some(key))?);
        }
        // An update has some files again. The last ones are the ones that the game uses.
        let mut files = BTreeMap::new();
        for (pak, content) in paks.iter().enumerate() {
            for (position, entry) in content.entries().iter().enumerate() {
                files.insert(entry.path.to_lowercase(), (pak, position));
            }
        }
        let mut files: Vec<_> = files.into_values().collect();
        files.sort_unstable();
        Ok(Self { paks, files })
    }

    fn entry(&self, (pak, position): (usize, usize)) -> (&Pak, &Entry) {
        let pak = &self.paks[pak];
        (pak, &pak.entries()[position])
    }

    /// What the files take once they are extracted.
    #[must_use]
    pub fn size(&self) -> u64 {
        let files = self.files.iter();
        files.map(|file| self.entry(*file).1.size).sum()
    }

    /// Extracts the files that the folder does not have. The other ones are never changed,
    /// because the person can have edited them.
    pub fn extract(&self, folder: &Path, observer: &mut Observer<'_>) -> Result<Extracted> {
        let total = self.size();
        let done = AtomicU64::new(0);
        let mut progress = |_| {
            let done = done.load(Ordering::Relaxed).min(total);
            check(observer, "extracting-game", done, total).is_ok()
        };
        let saved = moogle_parallel::map(&self.files, &mut progress, |file, stop| {
            let (pak, entry) = self.entry(*file);
            let mut read = 0;
            let result = save_new(folder, &entry.path, |output| {
                pak.read(entry, output, &mut |bytes| {
                    read += bytes;
                    done.fetch_add(bytes, Ordering::Relaxed);
                    !stop.requested()
                })
            });
            // The files that were already there are also done.
            done.fetch_add(entry.size.saturating_sub(read), Ordering::Relaxed);
            match result {
                Ok(()) => Ok(true),
                Err(PakError::Damaged(_) | PakError::Unsupported(_)) => Ok(false),
                Err(error) => Err(error.into()),
            }
        })
        .map_err(|failure| match failure {
            Failure::Cancelled => Error::Cancelled,
            Failure::Task(error) => error,
        })?;
        let files = saved.iter().filter(|saved| **saved).count();
        Ok(Extracted {
            files,
            missing: saved.len() - files,
        })
    }
}

/// In the order in which the game reads them: the last one wins.
fn official_paks(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut paks = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".pak") else {
            continue;
        };
        if stem.contains(OFFICIAL) && entry.file_type()?.is_file() {
            paks.push((update_of(stem), name, entry.path()));
        }
    }
    if paks.is_empty() {
        return Err(Error::Invalid("the game has no PAK files"));
    }
    paks.sort();
    Ok(paks.into_iter().map(|(.., path)| path).collect())
}

/// The number of an update, as in `pakchunk0-WindowsNoEditor_3_P`. The game itself is zero.
fn update_of(stem: &str) -> u32 {
    let Some(stem) = stem.strip_suffix("_P") else {
        return 0;
    };
    let number = stem.rsplit_once('_').map(|(_, number)| number.parse());
    number.map_or(1, |number| {
        number.map_or(1, |number: u32| number.saturating_add(2))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_formats_unreal_pak::PakWriter;
    use std::fs::File;
    use std::io::Cursor;
    use tempfile::TempDir;

    const KEY: &str = "0x000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const TALK: &str = "KINGDOM HEARTS III/Content/Text/talk.uasset";
    const MAP: &str = "KINGDOM HEARTS III/Content/Maps/map.umap";

    /// A game whose update has one of its files again.
    fn game() -> TempDir {
        let temp = tempfile::tempdir().unwrap();
        let paks = temp.path().join("KINGDOM HEARTS III/Content/Paks");
        fs::create_dir_all(paks.join("~mods")).unwrap();
        let write = |name: &str, files: &[(&str, &str)]| {
            let mut writer = PakWriter::new(File::create(paks.join(name)).unwrap());
            for (path, text) in files {
                let input = &mut Cursor::new(text.as_bytes());
                writer.add(path, input, &mut |_| true).unwrap();
            }
            writer.finish().unwrap();
        };
        let first = [(TALK, "old"), (MAP, "a map")];
        write("pakchunk0-WindowsNoEditor.pak", &first);
        write("pakchunk0-WindowsNoEditor_10_P.pak", &[(TALK, "new")]);
        write("pakchunk0-WindowsNoEditor_9_P.pak", &[(TALK, "older")]);
        write("other_P.pak", &[("KINGDOM HEARTS III/mod.txt", "a mod")]);
        write("~mods/mod_P.pak", &[(MAP, "a mod")]);
        temp
    }

    fn open(root: &Path) -> Result<GamePaks> {
        let key = Key::parse(KEY).unwrap();
        GamePaks::open(games::KH3_GAME, root, &key, &mut |_| true)
    }

    #[test]
    fn the_last_version_of_each_file_is_extracted() {
        let game = game();
        let folder = game.path().join("files");
        let paks = open(game.path()).unwrap();
        assert_eq!(paks.size(), 8);
        let edited = folder.join(MAP);
        fs::create_dir_all(edited.parent().unwrap()).unwrap();
        fs::write(&edited, "edited").unwrap();
        let mut last = (0, 0);
        let extracted = paks.extract(&folder, &mut |event| {
            last = (event.completed, event.total);
            true
        });
        let expected = Extracted {
            files: 2,
            missing: 0,
        };
        assert_eq!(extracted.unwrap(), expected);
        assert_eq!(last, (8, 8));
        assert_eq!(fs::read(folder.join(TALK)).unwrap(), b"new");
        assert_eq!(fs::read(&edited).unwrap(), b"edited");
        assert!(!folder.join("KINGDOM HEARTS III/mod.txt").exists());

        let stopped = paks.extract(&game.path().join("again"), &mut |_| false);
        assert!(matches!(stopped, Err(Error::Cancelled)));
    }

    #[test]
    fn a_folder_without_the_game_is_told() {
        let empty = tempfile::tempdir().unwrap();
        assert!(matches!(open(empty.path()), Err(Error::Io(_))));
        let paks = empty.path().join("KINGDOM HEARTS III/Content/Paks");
        fs::create_dir_all(paks).unwrap();
        assert!(matches!(open(empty.path()), Err(Error::Invalid(_))));
    }
}
