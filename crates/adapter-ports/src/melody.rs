//! The files of Melody of Memory, so that people can edit them and make mods.
//!
//! Almost all of them are encrypted, and the game only reads them that way. The person must have
//! the password.

use moogle_adapter_api::{BuildEvent, Observer};
use moogle_extraction::{Extracted, save_new};
use moogle_formats_mom_bundle::{Error as KeyError, Password, decrypt, encrypt, is_open};
use moogle_parallel::Failure;
use moogle_product_catalog::MELODY_FILES;
use moogle_transaction::{FileInstaller, TransactionState};
use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{Error, Result};

/// The rest of the files are never encrypted, or nobody knows how to read them.
const UNITY_FILES: &str = "AssetBundles/";
/// Two of these files are never in memory at the same time.
const LARGE: u64 = 32 * 1024 * 1024;

pub struct MelodyFiles {
    folder: PathBuf,
    files: Vec<GameFile>,
    password: Option<Password>,
}

/// A file of the game, by its path inside the folder of the files.
struct GameFile {
    path: String,
    size: u64,
}

impl MelodyFiles {
    /// `root` is the folder of the game. Without the password, only some files can be read. It
    /// fails when the password is not the one of the game.
    pub fn open(root: &Path, password: Option<Password>) -> Result<Self> {
        let folder = root.join(MELODY_FILES).canonicalize()?;
        let mut files = Vec::new();
        list(&folder, "", &mut files)?;
        let opened = Self {
            folder,
            files,
            password,
        };
        if opened.password.is_some()
            && let Some(encrypted) = opened.first_encrypted()?
        {
            opened.read(encrypted)?;
        }
        Ok(opened)
    }

    /// The path with the capital letters of the game, or `None` when it does not have the file.
    #[must_use]
    pub fn find(&self, path: &str) -> Option<String> {
        let file = self.folder.join(path).canonicalize().ok()?;
        let path = file.strip_prefix(&self.folder).ok()?.to_str()?;
        file.is_file().then(|| path.replace('\\', "/"))
    }

    /// Whether a file of the person says the same as the one of the game.
    pub fn is_same(&self, path: &str, file: &Path) -> Result<bool> {
        let game = self.folder.join(path);
        if !game.is_file() {
            return Ok(false);
        }
        if fs::metadata(&game)?.len() == fs::metadata(file)?.len() {
            return Ok(fs::read(game)? == fs::read(file)?);
        }
        let game = self.read(path);
        Ok(matches!(game, Ok(game) if game == fs::read(file)?))
    }

    /// A file of a mod, as the game needs it: encrypted if the one of the game is.
    pub fn for_the_game(&self, path: &str, contents: Vec<u8>) -> Result<Vec<u8>> {
        if !path.starts_with(UNITY_FILES) || !is_open(&contents) || !self.is_encrypted(path)? {
            return Ok(contents);
        }
        let password = self.password.as_ref().ok_or(Error::NeedsKey)?;
        Ok(encrypt(contents, password))
    }

    /// A new file is taken for an open one.
    fn is_encrypted(&self, path: &str) -> Result<bool> {
        let file = self.folder.join(path);
        if !file.is_file() {
            return Ok(false);
        }
        let mut start = Vec::new();
        File::open(file)?.take(16).read_to_end(&mut start)?;
        Ok(!is_open(&start))
    }

    /// The contents of a file, without its encryption.
    fn read(&self, path: &str) -> Result<Vec<u8>> {
        let contents = fs::read(self.folder.join(path))?;
        if !path.starts_with(UNITY_FILES) || is_open(&contents) {
            return Ok(contents);
        }
        let password = self.password.as_ref().ok_or(Error::NeedsKey)?;
        Ok(decrypt(contents, password)?)
    }

    /// Extracts the files that the folder does not have. The other ones are never changed,
    /// because the person can have edited them.
    pub fn extract(&self, folder: &Path, observer: &mut Observer<'_>) -> Result<Extracted> {
        if self.password.is_none() && self.first_encrypted()?.is_some() {
            return Err(Error::NeedsKey);
        }
        let total = self.files.iter().map(|file| file.size).sum();
        let done = AtomicU64::new(0);
        let mut progress = |_| {
            observer(BuildEvent {
                phase: "extracting-game",
                completed: done.load(Ordering::Relaxed),
                total,
            })
        };
        let one_large = Mutex::new(());
        let saved = moogle_parallel::map(&self.files, &mut progress, |file, _| {
            let _turn = (file.size > LARGE).then(|| one_large.lock());
            let result = save_new(folder, &file.path, |output| {
                output.write_all(&self.read(&file.path)?)?;
                Ok(())
            });
            done.fetch_add(file.size, Ordering::Relaxed);
            match result {
                Ok(()) => Ok(true),
                Err(Error::Key(_)) => Ok(false),
                Err(error) => Err(error),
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

    fn first_encrypted(&self) -> Result<Option<&str>> {
        for file in &self.files {
            if file.path.starts_with(UNITY_FILES) && self.is_encrypted(&file.path)? {
                return Ok(Some(&file.path));
            }
        }
        Ok(None)
    }
}

/// Whether there are mods in the game, so its files are not the original ones.
pub fn has_installed_mods(root: &Path) -> Result<bool> {
    let Some(installer) = FileInstaller::open_existing(root)? else {
        return Ok(false);
    };
    let transactions = installer.transactions()?;
    let mut states = transactions.iter().map(|journal| journal.state());
    Ok(states.any(|state| state != TransactionState::RolledBack))
}

fn list(root: &Path, folder: &str, files: &mut Vec<GameFile>) -> Result<()> {
    for entry in fs::read_dir(root.join(folder))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            list(root, &format!("{folder}{name}/"), files)?;
        } else if kind.is_file() {
            files.push(GameFile {
                path: format!("{folder}{name}"),
                size: entry.metadata()?.len(),
            });
        }
    }
    Ok(())
}

impl From<KeyError> for Error {
    fn from(error: KeyError) -> Self {
        Self::Key(error)
    }
}
