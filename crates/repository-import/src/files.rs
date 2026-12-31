//! Reads the files of a repository without leaving its folder.

use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};
use std::time::Duration;

use crate::error::ImportError;

/// Windows does not rename what an antivirus is reading, so it tries again.
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let mut attempts = 0;
    loop {
        match fs::rename(from, to) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied && attempts < 60 => {
                attempts += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
}

/// The PAK files are the mods of the Unreal games.
pub(crate) fn is_pak(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".pak")
}

pub(crate) fn repository_path(root: &Path, name: &str) -> PathBuf {
    root.join(name.replace('/', MAIN_SEPARATOR_STR))
}

/// The name of a file with the capital letters that it has on the disk. `None` when `name` is
/// already right or there is no such file.
pub(crate) fn name_on_disk(root: &Path, name: &str) -> Option<String> {
    if safe_virtual_path(name).is_err() || repository_path(root, name).exists() {
        return None;
    }
    let mut folder = root.to_path_buf();
    let mut parts = Vec::new();
    for part in name.split('/') {
        let names = fs::read_dir(&folder).ok()?;
        let real = names
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .find(|real| real.eq_ignore_ascii_case(part))?;
        folder.push(&real);
        parts.push(real);
    }
    Some(parts.join("/"))
}

/// Reads a file of at most `limit` bytes. Links are not followed.
pub(crate) fn read_repository_file(
    root: &Path,
    name: &str,
    limit: u64,
) -> Result<Vec<u8>, ImportError> {
    safe_virtual_path(name)?;
    let root = root.canonicalize()?;
    let mut path = root.clone();
    for part in name.split('/') {
        path.push(part);
        let metadata =
            fs::symlink_metadata(&path).map_err(|_| ImportError::MissingSource(name.to_owned()))?;
        if metadata.file_type().is_symlink() {
            return Err(ImportError::UnsupportedFile(name.to_owned()));
        }
    }
    if !fs::metadata(&path)?.is_file() || !path.canonicalize()?.starts_with(&root) {
        return Err(ImportError::UnsafePath(name.to_owned()));
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(ImportError::TooLarge);
    }
    Ok(bytes)
}

/// Digest of a file, which `name` identifies in the messages.
pub(crate) fn hash_file(path: &Path, name: &str) -> Result<String, ImportError> {
    let mut file = File::open(path)?;
    let mut first = [0_u8; 128];
    let first_len = file.read(&mut first)?;
    if first[..first_len].starts_with(b"version https://git-lfs.github.com/spec/v1") {
        return Err(ImportError::GitLfs(name.to_owned()));
    }
    let mut hasher = Sha256::new();
    hasher.update(&first[..first_len]);
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub(crate) fn validate_text(field: &str, value: &str) -> Result<(), ImportError> {
    if value.trim().is_empty() || value.len() > 256 {
        return Err(ImportError::Manifest(format!(
            "the {field} field is invalid"
        )));
    }
    Ok(())
}

/// Rejects paths that could leave the repository or the game folder.
pub(crate) fn safe_virtual_path(value: &str) -> Result<(), ImportError> {
    if value.is_empty()
        || value.len() > 4096
        || value.starts_with('/')
        || value.contains('\\')
        || value.contains(':')
        || value.contains('\0')
        || value
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
    {
        return Err(ImportError::UnsafePath(value.to_owned()));
    }
    Ok(())
}
