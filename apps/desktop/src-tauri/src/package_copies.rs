//! The library keeps its own copy of every imported mod in the application data folder.
//! Copies that no library entry uses any more are deleted here.
use moogle_library::ModLibrary;
use std::fs;
use std::path::{Path, PathBuf};

pub fn folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    app.path()
        .app_data_dir()
        .map(|data| data.join("packages"))
        .map_err(|error| error.to_string())
}

/// Deletes the `candidates` that are regular files directly inside `packages` and that no
/// entry of `library` uses. Anything elsewhere, such as the file the user picked to import,
/// is left alone. Save the library first: a leftover copy is harmless, a missing one is not.
pub fn remove_unused(packages: &Path, library: &ModLibrary, candidates: &[PathBuf]) -> usize {
    let Ok(packages) = packages.canonicalize() else {
        return 0;
    };
    candidates
        .iter()
        .filter(|path| {
            fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
                && path.canonicalize().is_ok_and(|path| {
                    path.parent() == Some(packages.as_path())
                        && !library
                            .packages
                            .iter()
                            .any(|record| record.path.canonicalize().is_ok_and(|used| used == path))
                })
        })
        .filter(|path| fs::remove_file(path).is_ok())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_library::PackageRecord;

    #[test]
    fn only_unused_copies_inside_the_packages_folder_are_deleted() {
        let data = tempfile::tempdir().unwrap();
        let packages = data.path().join("packages");
        fs::create_dir_all(packages.join("nested")).unwrap();
        let file = |path: PathBuf| {
            fs::write(&path, b"mod").unwrap();
            path
        };
        let unused = file(packages.join("unused.khmod"));
        let used = file(packages.join("used.khmod"));
        let nested = file(packages.join("nested").join("nested.khmod"));
        let original = file(data.path().join("original.khmod"));
        let library = ModLibrary {
            packages: vec![PackageRecord {
                path: used.clone(),
                ..crate::default_profile::tests::record("used")
            }],
            ..ModLibrary::default()
        };

        let candidates = [
            unused.clone(),
            used.clone(),
            nested.clone(),
            original.clone(),
            packages.join("missing.khmod"),
            packages.join("nested"),
        ];
        assert_eq!(remove_unused(&packages, &library, &candidates), 1);
        assert!(!unused.exists());
        assert!(used.exists() && nested.exists() && original.exists());
    }
}
