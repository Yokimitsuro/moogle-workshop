use moogle_domain::ModId;
use moogle_library::PackageKey;
use moogle_library_store::LibraryStore;
use moogle_mod_package::{ModPackage, PackageLimits};
use semver::Version;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

/// One library change at a time. Commands that wait for this lock must be `async`,
/// because Tauri runs the others on the window thread and the wait would freeze it.
pub(crate) type LibraryWrite = Mutex<()>;

pub(crate) fn open_local_package(path: String) -> Result<(PathBuf, ModPackage), String> {
    if path.is_empty() || path.len() > 4096 {
        return Err("La ruta del paquete no es válida".to_owned());
    }
    let path = PathBuf::from(path);
    if !path.is_absolute() || !path.is_file() {
        return Err("El paquete debe ser un archivo local existente".to_owned());
    }
    let path = path.canonicalize().map_err(|error| error.to_string())?;
    let package =
        ModPackage::open(&path, &PackageLimits::default()).map_err(|error| error.to_string())?;
    Ok((path, package))
}

pub(crate) fn app_library_store(app: &tauri::AppHandle) -> Result<LibraryStore, String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    LibraryStore::new(data_dir.join("library.json")).map_err(|error| error.to_string())
}

pub(crate) fn package_key(mod_id: String, version: String) -> Result<PackageKey, String> {
    Ok(PackageKey {
        mod_id: ModId::new(mod_id).map_err(|error| error.to_string())?,
        version: Version::parse(&version).map_err(|error| error.to_string())?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_inspection_rejects_non_absolute_paths_before_opening() {
        assert!(open_local_package("relative.khmod".to_owned()).is_err());
    }
}
