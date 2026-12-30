use crate::error::StoreError;
use moogle_library::ModLibrary;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

/// Maximum serialized library size accepted from disk.
pub const MAX_LIBRARY_BYTES: u64 = 16 * 1024 * 1024;

/// Application-owned location for one local library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryStore {
    path: PathBuf,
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
