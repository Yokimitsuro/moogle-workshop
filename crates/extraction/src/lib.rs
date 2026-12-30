//! What is the same for every game when its files are taken out of it.

use md5::{Digest as _, Md5};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extracted {
    /// Files that are now in the folder.
    pub files: usize,
    /// Files of the game that could not be extracted.
    pub missing: usize,
}

/// The date of an extracted file. Each name has its own one, so a file with another date was
/// edited, or it is a copy of another file.
#[must_use]
pub fn extraction_date(path: &str) -> SystemTime {
    /// 28 March 2002.
    const FIRST: u64 = 1_017_273_600;
    let digest = Md5::digest(path.to_ascii_lowercase());
    let number = u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]) % (1 << 26);
    // Some disks only keep even seconds.
    SystemTime::UNIX_EPOCH + Duration::from_secs(FIRST + u64::from(number) * 2)
}

/// Writes a file of the game in the folder. If there is already one with that name, it stays,
/// because the person can have edited it.
pub fn save_new<E: From<io::Error>>(
    folder: &Path,
    path: &str,
    write: impl FnOnce(&mut File) -> Result<(), E>,
) -> Result<(), E> {
    let file = folder.join(path);
    if file.exists() {
        return Ok(());
    }
    let folder = file.parent().map_or_else(PathBuf::new, Path::to_owned);
    fs::create_dir_all(&folder)?;
    // The file appears only when it is complete.
    let mut temporary = NamedTempFile::new_in(&folder)?;
    write(temporary.as_file_mut())?;
    // Without its date, the file is taken for an edited one.
    let _ = temporary.as_file().set_modified(extraction_date(path));
    match temporary.persist_noclobber(&file) {
        // Some disks cannot rename without replacing.
        Err(error) if !file.exists() => {
            error.file.persist(&file).map_err(|error| error.error)?;
            Ok(())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    #[test]
    fn each_name_has_its_own_date() {
        assert_eq!(extraction_date("obj/A.mdlx"), extraction_date("OBJ/a.mdlx"));
        assert_ne!(extraction_date("obj/A.mdlx"), extraction_date("obj/B.mdlx"));
    }

    #[test]
    fn a_file_is_written_once_and_whole() {
        let temp = tempfile::tempdir().unwrap();
        let save = |text: &'static str| {
            save_new(temp.path(), "obj/a.bin", |file| {
                file.write_all(text.as_bytes())
            })
        };
        let broken = save_new(temp.path(), "obj/a.bin", |file| {
            file.write_all(b"half")?;
            Err(io::Error::other("stopped"))
        });
        assert!(broken.is_err());
        assert_eq!(fs::read_dir(temp.path().join("obj")).unwrap().count(), 0);
        save("first").unwrap();
        save("second").unwrap();
        let file = temp.path().join("obj/a.bin");
        assert_eq!(fs::read(&file).unwrap(), b"first");
        let date = fs::metadata(file).unwrap().modified().unwrap();
        assert_eq!(date, extraction_date("obj/a.bin"));
    }
}
