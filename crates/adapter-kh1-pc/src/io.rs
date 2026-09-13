use crate::{BuildEvent, Error, Observer, Result};
use moogle_domain::Digest;
use moogle_formats_pc_package::{MAX_PACKAGE, copy_range};
use std::fs::{self, File};
use std::path::{Component, Path, PathBuf};

fn node(path: &Path, directory: bool) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(Error::Invalid("reparse point"));
        }
    }
    if meta.file_type().is_symlink()
        || (directory && !meta.is_dir())
        || (!directory && !meta.is_file())
    {
        return Err(Error::Invalid("unexpected filesystem node"));
    }
    Ok(())
}

pub fn root(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() {
        return Err(Error::Invalid("absolute local root required"));
    }
    for part in path.components() {
        match part {
            Component::ParentDir | Component::CurDir => return Err(Error::Invalid("unsafe root")),
            Component::Prefix(p) => {
                if !matches!(
                    p.kind(),
                    std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
                ) {
                    return Err(Error::Invalid("local filesystem required"));
                }
                continue;
            }
            _ => (),
        }
    }
    // The supplied root is the trust boundary. Its ancestors may legitimately
    // contain platform-managed links (for example, /var on macOS), so resolve
    // them once instead of rejecting them. Descendants are still checked with
    // `symlink_metadata` by `file` and may not contain links or reparse points.
    node(path, true)?;
    let canonical = path.canonicalize()?;
    if canonical.parent().is_none() {
        return Err(Error::Invalid("drive root is not an installation"));
    }
    node(&canonical, true)?;
    Ok(canonical)
}

pub fn file(root: &Path, relative: &Path) -> Result<PathBuf> {
    if relative.as_os_str().is_empty() {
        return Err(Error::Invalid("empty relative path"));
    }
    let mut path = root.to_owned();
    node(&path, true)?;
    let mut parts = relative.components().peekable();
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            return Err(Error::Invalid("unsafe relative path"));
        };
        if name.to_str().is_none_or(|n| n.contains([':', '\\'])) {
            return Err(Error::Invalid("unsafe relative path"));
        }
        path.push(name);
        node(&path, parts.peek().is_some())?;
    }
    Ok(path)
}

pub fn hash(path: &Path, observer: &mut Observer<'_>) -> Result<Digest> {
    node(path, false)?;
    let mut input = File::open(path)?;
    let len = input.metadata()?.len();
    if len > MAX_PACKAGE {
        return Err(Error::Invalid("file size limit"));
    }
    let bytes = copy_range(
        &mut input,
        &mut std::io::sink(),
        0,
        len,
        &mut |done, total| {
            observer(BuildEvent {
                phase: "verifying",
                completed: done,
                total,
            })
        },
    )?;
    if input.metadata()?.len() != len {
        return Err(Error::Changed);
    }
    Ok(Digest::new(bytes))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn root_accepts_a_real_directory_below_a_linked_ancestor() {
        let temporary = tempfile::tempdir().unwrap();
        let real_parent = temporary.path().join("real");
        let root_directory = real_parent.join("game");
        fs::create_dir_all(&root_directory).unwrap();
        let linked_parent = temporary.path().join("linked");
        symlink(&real_parent, &linked_parent).unwrap();

        assert_eq!(
            root(&linked_parent.join("game")).unwrap(),
            root_directory.canonicalize().unwrap()
        );
    }

    #[test]
    fn root_rejects_a_link_as_the_trust_boundary() {
        let temporary = tempfile::tempdir().unwrap();
        let real_root = temporary.path().join("game");
        fs::create_dir(&real_root).unwrap();
        let linked_root = temporary.path().join("linked-game");
        symlink(&real_root, &linked_root).unwrap();

        assert!(matches!(
            root(&linked_root),
            Err(Error::Invalid("unexpected filesystem node"))
        ));
    }
}
