//! Checks that a path is inside the game and that no part of it is a link.

use crate::InstallError;
use crate::disk::{MAX_LEVELS, WORKSPACE};
use moogle_domain::InstallPath;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Component, Path, PathBuf};

fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_type().is_symlink() || metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

/// Whether something failed only because the file or folder does not exist.
pub(crate) fn is_missing(error: &InstallError) -> bool {
    matches!(error, InstallError::Io(error) if error.kind() == io::ErrorKind::NotFound)
}

/// The data of a file or a folder. Links are an error.
pub(crate) fn node(path: &Path, directory: bool) -> Result<Metadata, InstallError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))?;
    if is_link(&metadata)
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(InstallError::UnsafePath(path.to_owned()));
    }
    Ok(metadata)
}

pub(crate) fn root(path: &Path) -> Result<PathBuf, InstallError> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(InstallError::UnsafePath(path.to_owned()));
    }
    for component in path.components() {
        // A Windows disk prefix on its own is not an absolute directory yet.
        if let Component::Prefix(prefix) = component
            && !matches!(
                prefix.kind(),
                std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
            )
        {
            return Err(InstallError::UnsafePath(path.to_owned()));
        }
    }
    // The folder of the game can be behind a link, such as /var on macOS. Nothing below it can.
    node(path, true)?;
    let canonical = path.canonicalize()?;
    node(&canonical, true)?;
    Ok(canonical)
}

/// A key that is the same for every way to write a path. It refuses the names that Windows
/// does not accept, also on other systems.
pub(crate) fn portable(path: &InstallPath) -> Result<String, InstallError> {
    let reject = || InstallError::UnsafePath(path.as_path().to_owned());
    let mut components = Vec::new();
    for component in path.as_path().components() {
        let Component::Normal(name) = component else {
            return Err(reject());
        };
        let name = name.to_str().ok_or_else(reject)?;
        let stem = name
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if name.is_empty()
            || name.len() > 255
            || !name.is_ascii()
            || name.bytes().any(|b| b < 32 || b"<>:\"|?*\\/".contains(&b))
            || name.ends_with(['.', ' '])
            || matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && matches!(stem.as_bytes()[3], b'1'..=b'9'))
        {
            return Err(reject());
        }
        components.push(name.to_ascii_lowercase());
    }
    let key = components.join("/");
    if key.len() > 2048 || components.first().is_none_or(|c| c == WORKSPACE) {
        return Err(reject());
    }
    Ok(key)
}

/// The path of a file whose folder exists.
pub(crate) fn file_at(root: &Path, relative: &InstallPath) -> Result<PathBuf, InstallError> {
    destination_at(root, relative, false).map(|(path, _)| path)
}

/// The path of a file, and the folders that it needs and do not exist, in the order to create
/// them. Without `allow_missing`, every folder must exist.
pub(crate) fn destination_at(
    root: &Path,
    relative: &InstallPath,
    allow_missing: bool,
) -> Result<(PathBuf, Vec<InstallPath>), InstallError> {
    portable(relative)?;
    node(root, true)?;
    let path = root.join(relative.as_path());
    let mut cursor = root.to_owned();
    let mut missing = Vec::new();
    let components: Vec<_> = relative.as_path().components().collect();
    if components.len() > MAX_LEVELS {
        return Err(InstallError::Limit);
    }
    for component in &components[..components.len() - 1] {
        cursor.push(component);
        match node(&cursor, true) {
            Ok(_) => (),
            Err(error) if allow_missing && is_missing(&error) => {
                missing.push(
                    InstallPath::new(cursor.strip_prefix(root).unwrap().to_owned())
                        .map_err(|_| InstallError::UnsafePath(cursor.clone()))?,
                );
                continue;
            }
            Err(error) => return Err(error),
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if fs::metadata(&cursor)?.dev() != fs::metadata(root)?.dev() {
                return Err(InstallError::UnsafePath(cursor));
            }
        }
    }
    match node(&path, false) {
        Ok(_) => (),
        Err(error) if is_missing(&error) => (),
        Err(error) => return Err(error),
    }
    Ok((path, missing))
}

#[cfg(all(test, unix))]
mod root_tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn accepts_a_real_root_below_a_linked_system_style_ancestor() {
        let temporary = tempfile::tempdir().unwrap();
        let real_parent = temporary.path().join("real");
        let installation = real_parent.join("game");
        fs::create_dir_all(&installation).unwrap();
        let linked_parent = temporary.path().join("linked");
        symlink(&real_parent, &linked_parent).unwrap();

        assert_eq!(
            root(&linked_parent.join("game")).unwrap(),
            installation.canonicalize().unwrap()
        );
    }

    #[test]
    fn rejects_a_link_as_the_selected_root() {
        let temporary = tempfile::tempdir().unwrap();
        let installation = temporary.path().join("game");
        fs::create_dir(&installation).unwrap();
        let linked_root = temporary.path().join("linked-game");
        symlink(&installation, &linked_root).unwrap();

        assert!(matches!(
            root(&linked_root),
            Err(InstallError::UnsafePath(path)) if path == linked_root
        ));
    }
}
