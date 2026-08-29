//! Bounded, atomic persistence for the local mod library.

use moogle_library::{LibraryError, ModLibrary};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;
use thiserror::Error;

/// Maximum serialized library size accepted from disk.
pub const MAX_LIBRARY_BYTES: u64 = 16 * 1024 * 1024;

/// Application-owned location for one local library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryStore {
    path: PathBuf,
}

/// Failure while loading or atomically saving a local library.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The configured path must be absolute and end in `.json`.
    #[error("library path must be an absolute .json file path: {0}")]
    InvalidPath(PathBuf),
    /// A symbolic link was rejected to keep writes inside the application path.
    #[error("library path cannot be a symbolic link: {0}")]
    SymbolicLink(PathBuf),
    /// Serialized state exceeded its resource limit.
    #[error("library exceeds the maximum serialized size of {MAX_LIBRARY_BYTES} bytes")]
    TooLarge,
    /// The state model failed validation.
    #[error(transparent)]
    InvalidState(#[from] LibraryError),
    /// JSON was malformed or could not be serialized.
    #[error("invalid library JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// A filesystem operation failed.
    #[error("library filesystem error: {0}")]
    Io(#[from] io::Error),
    /// The temporary file could not atomically replace the destination.
    #[error("could not atomically replace the library: {0}")]
    Persist(#[from] tempfile::PersistError),
}

impl LibraryStore {
    /// Creates a store at an application-owned absolute JSON path.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let path = path.into();
        if !valid_store_path(&path) {
            return Err(StoreError::InvalidPath(path));
        }
        Ok(Self { path })
    }

    /// Returns the configured state path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads and validates state, returning an empty library when no file exists.
    pub fn load(&self) -> Result<ModLibrary, StoreError> {
        let metadata = match fs::symlink_metadata(&self.path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(ModLibrary::default());
            }
            Err(error) => return Err(error.into()),
        };
        if metadata.file_type().is_symlink() {
            return Err(StoreError::SymbolicLink(self.path.clone()));
        }
        if !metadata.is_file() {
            return Err(StoreError::InvalidPath(self.path.clone()));
        }
        if metadata.len() > MAX_LIBRARY_BYTES {
            return Err(StoreError::TooLarge);
        }

        let file = File::open(&self.path)?;
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        BufReader::new(file)
            .take(MAX_LIBRARY_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_LIBRARY_BYTES {
            return Err(StoreError::TooLarge);
        }
        let library: ModLibrary = serde_json::from_slice(&bytes)?;
        library.validate()?;
        Ok(library)
    }

    /// Validates and atomically replaces the serialized state.
    pub fn save(&self, library: &ModLibrary) -> Result<(), StoreError> {
        library.validate()?;
        reject_symlink_if_present(&self.path)?;
        let parent = self
            .path
            .parent()
            .ok_or_else(|| StoreError::InvalidPath(self.path.clone()))?;
        fs::create_dir_all(parent)?;

        let mut temporary = NamedTempFile::new_in(parent)?;
        {
            let mut writer = BufWriter::new(temporary.as_file_mut());
            serde_json::to_writer_pretty(&mut writer, library)?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
        if temporary.as_file().metadata()?.len() > MAX_LIBRARY_BYTES {
            return Err(StoreError::TooLarge);
        }
        temporary.as_file().sync_all()?;
        temporary.persist(&self.path)?;
        sync_parent(parent)?;
        Ok(())
    }
}

fn valid_store_path(path: &Path) -> bool {
    path.is_absolute()
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        && path.file_name().is_some()
}

fn reject_symlink_if_present(path: &Path) -> Result<(), StoreError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(StoreError::SymbolicLink(path.to_path_buf()))
        }
        Ok(metadata) if !metadata.is_file() => Err(StoreError::InvalidPath(path.to_path_buf())),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(unix)]
fn sync_parent(parent: &Path) -> Result<(), io::Error> {
    File::open(parent)?.sync_all()
}

#[cfg(not(unix))]
fn sync_parent(_parent: &Path) -> Result<(), io::Error> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::EditionId;

    #[test]
    fn missing_store_loads_an_empty_valid_library() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let store = LibraryStore::new(directory.path().join("library.json")).expect("valid path");
        let library = store.load().expect("missing store is empty");

        assert_eq!(library, ModLibrary::default());
    }

    #[test]
    fn save_and_load_round_trip_validated_state() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let store = LibraryStore::new(directory.path().join("nested/library.json"))
            .expect("valid store path");
        let mut library = ModLibrary::default();
        library
            .create_profile(
                "KH 1.5+2.5",
                EditionId::new("kh-1.5-2.5").expect("valid edition"),
            )
            .expect("valid profile");

        store.save(&library).expect("save state");
        assert_eq!(store.load().expect("load state"), library);
    }

    #[test]
    fn relative_paths_and_malformed_state_are_rejected() {
        assert!(matches!(
            LibraryStore::new("library.json"),
            Err(StoreError::InvalidPath(_))
        ));

        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join("library.json");
        fs::write(&path, b"{ not-json").expect("write malformed fixture");
        let store = LibraryStore::new(path).expect("valid path");
        assert!(matches!(store.load(), Err(StoreError::Json(_))));
    }

    #[test]
    fn oversized_state_is_rejected_before_parsing() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join("library.json");
        let file = File::create(&path).expect("create fixture");
        file.set_len(MAX_LIBRARY_BYTES + 1)
            .expect("extend sparse fixture");
        let store = LibraryStore::new(path).expect("valid path");

        assert!(matches!(store.load(), Err(StoreError::TooLarge)));
    }
}
