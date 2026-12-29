//! Shows the folder of the mods, and moves them to another one.

use moogle_library::ModLibrary;
use moogle_library_store::LibraryStore;
use moogle_product_catalog::KH_PRODUCTS;
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use tauri::Manager as _;
use tauri_plugin_opener::OpenerExt as _;
use tempfile::NamedTempFile;

use super::package_copies::remove_unused;
use super::storage::Storage;
use super::store::{LibraryWrite, app_library_store};
use crate::host::display_path;
use crate::imports::jobs::Job;
use crate::khmelonmix::copy_saved_games;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModsFolder {
    folder: String,
    /// Not the usual folder of the application.
    chosen: bool,
    size: u64,
}

#[tauri::command(async)]
pub(crate) fn mods_folder(app: tauri::AppHandle) -> Result<ModsFolder, String> {
    Ok(describe(&Storage::read(&app)?))
}

fn describe(storage: &Storage) -> ModsFolder {
    let packages = storage.packages();
    let files = fs::read_dir(&packages).into_iter().flatten().flatten();
    let sizes = files.filter_map(|file| file.metadata().ok());
    ModsFolder {
        folder: display_path(storage.chosen().unwrap_or(&packages)),
        chosen: storage.chosen().is_some(),
        size: sizes.map(|metadata| metadata.len()).sum(),
    }
}

#[tauri::command(async)]
pub(crate) fn open_mods_folder(app: tauri::AppHandle) -> Result<(), String> {
    let storage = Storage::read(&app)?;
    storage.require_folder()?;
    let packages = storage.packages();
    fs::create_dir_all(&packages).map_err(|error| error.to_string())?;
    app.opener()
        .open_path(display_path(&packages), None::<&str>)
        .map_err(|error| error.to_string())
}

/// Without a folder, the mods go back to the usual one.
#[tauri::command]
pub(crate) async fn move_mods_folder(
    app: tauri::AppHandle,
    folder: Option<String>,
    operation_id: String,
) -> Result<ModsFolder, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // No mod can be added while they are being moved.
        let job = Job::start(&app, operation_id)?;
        let current = Storage::read(&app)?;
        let folder = folder.map(|folder| check_folder(&folder)).transpose()?;
        let next = current.with_folder(folder);
        if next.chosen() == current.chosen() {
            return Ok(describe(&current));
        }
        let store = app_library_store(&app)?;
        let library = store.load().map_err(|error| error.to_string())?;
        let copies = Copies::make(&library, &current, &next, &mut |done, total| {
            job.progress("moving", done, Some(total));
            job.check()
        })?;
        let library_write = app.state::<LibraryWrite>();
        let _guard = library_write.lock().map_err(|error| error.to_string())?;
        job.commit()?;
        copies.use_them(&store, &current, &next)?;
        Ok(describe(&next))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// A folder where files can be written, and that is not part of a game.
pub(crate) fn check_folder(folder: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(folder);
    if !path.is_absolute() || folder.len() > 1024 || NamedTempFile::new_in(&path).is_err() {
        return Err("This folder cannot be used for the mods.".into());
    }
    let is_game = |folder: &Path| {
        KH_PRODUCTS.iter().any(|product| {
            moogle_installation_pc::validate_product_root(product.id, folder)
                .is_ok_and(|report| report.matched().is_some())
        })
    };
    if path.ancestors().any(is_game) {
        return Err("Choose a folder that is not inside a game.".into());
    }
    Ok(path)
}

/// The mods in their new folder.
#[derive(Default)]
struct Copies {
    /// The old and the new path of each one.
    files: Vec<(PathBuf, PathBuf)>,
    /// The files that were not there before. They are deleted if they are not used in the end.
    created: Vec<PathBuf>,
}

impl Copies {
    fn make(
        library: &ModLibrary,
        current: &Storage,
        next: &Storage,
        progress: &mut dyn FnMut(u64, u64) -> Result<(), String>,
    ) -> Result<Self, String> {
        let mut copies = Self::default();
        let Ok(source) = current.packages().canonicalize() else {
            return Ok(copies);
        };
        let target = next.packages();
        fs::create_dir_all(&target).map_err(|error| error.to_string())?;
        if target.canonicalize().is_ok_and(|target| target == source) {
            return Ok(copies);
        }
        let mut mods = Vec::new();
        for record in &library.packages {
            let is_ours = record
                .path
                .canonicalize()
                .is_ok_and(|path| path.parent() == Some(source.as_path()));
            if is_ours && let Ok(metadata) = fs::metadata(&record.path) {
                mods.push((&record.path, metadata.len()));
            }
        }
        let total = mods.iter().map(|(_, size)| size).sum();
        let mut done = 0;
        progress(0, total)?;
        for (path, size) in mods {
            let name = path.file_name().ok_or("Invalid package path")?;
            let copy = target.join(name);
            let existed = copy.exists();
            // In the same disk there is nothing to copy.
            if fs::hard_link(path, &copy).is_err() {
                let free = fs2::available_space(&target).map_err(|error| error.to_string())?;
                if free < total - done {
                    return Err("There is not enough free space in this folder.".into());
                }
                copy_file(path, &copy, size, &mut |bytes| {
                    progress(done + bytes, total)
                })?;
            }
            if !existed {
                copies.created.push(copy.clone());
            }
            copies.files.push((path.clone(), copy));
            done += size;
            progress(done, total)?;
        }
        Ok(copies)
    }

    /// Changes the library and the settings, and then deletes the old files. The profiles can
    /// have changed in the meantime.
    fn use_them(
        mut self,
        store: &LibraryStore,
        current: &Storage,
        next: &Storage,
    ) -> Result<(), String> {
        let before = store.load().map_err(|error| error.to_string())?;
        let mut library = before.clone();
        for record in &mut library.packages {
            if let Some((_, copy)) = self.files.iter().find(|(path, _)| *path == record.path) {
                record.path.clone_from(copy);
            }
        }
        let games = copy_saved_games(&current.ds_games(), &next.ds_games())?;
        store.save(&library).map_err(|error| error.to_string())?;
        if let Err(error) = next.save() {
            store.save(&before).map_err(|error| error.to_string())?;
            return Err(error);
        }
        let created = std::mem::take(&mut self.created);
        let old: Vec<_> = self.files.iter().map(|(path, _)| path.clone()).collect();
        remove_unused(&current.packages(), &library, &old);
        // Somebody can have deleted a mod while it was copied.
        remove_unused(&next.packages(), &library, &created);
        for file in games {
            let _ = fs::remove_file(file);
        }
        // The folders stay if they have something else.
        let _ = fs::remove_dir(current.ds_games());
        let _ = fs::remove_dir(current.packages());
        let _ = fs::remove_dir(current.import_staging());
        let _ =
            moogle_adapter_pc::lua_backend::keep_active_profile_caches(&current.prepared().current);
        Ok(())
    }
}

impl Drop for Copies {
    fn drop(&mut self) {
        for copy in &self.created {
            let _ = fs::remove_file(copy);
        }
    }
}

fn copy_file(
    source: &Path,
    target: &Path,
    size: u64,
    progress: &mut dyn FnMut(u64) -> Result<(), String>,
) -> Result<(), String> {
    let folder = target.parent().ok_or("Invalid package path")?;
    let mut input = File::open(source).map_err(|error| error.to_string())?;
    let mut output = NamedTempFile::new_in(folder).map_err(|error| error.to_string())?;
    let mut buffer = vec![0; 1024 * 1024];
    let mut done = 0;
    loop {
        let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        output
            .write_all(&buffer[..count])
            .map_err(|error| error.to_string())?;
        done += count as u64;
        progress(done)?;
    }
    if done != size {
        return Err("A mod changed while it was being moved.".into());
    }
    output
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    output.persist(target).map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_library::PackageRecord;

    struct Fixture {
        temp: tempfile::TempDir,
        store: LibraryStore,
        current: Storage,
        next: Storage,
    }

    impl Fixture {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let data = temp.path().join("data");
            let current = Storage::open(data.clone(), temp.path().join("cache"));
            let folder = temp.path().join("chosen");
            fs::create_dir_all(current.packages()).unwrap();
            fs::create_dir_all(&folder).unwrap();
            let store = LibraryStore::new(data.join("library.json")).unwrap();
            let next = current.with_folder(Some(folder));
            let f = Self {
                temp,
                store,
                current,
                next,
            };
            let mut library = ModLibrary::default();
            for name in ["one", "two"] {
                let path = f.current.packages().join(name).with_extension("khmod");
                fs::write(&path, name).unwrap();
                library
                    .import_package(PackageRecord {
                        path,
                        ..crate::profiles::fixture::record(name)
                    })
                    .unwrap();
            }
            f.store.save(&library).unwrap();
            f
        }

        fn copies(&self) -> Copies {
            let library = self.store.load().unwrap();
            Copies::make(&library, &self.current, &self.next, &mut |_, _| Ok(())).unwrap()
        }
    }

    fn files(folder: &Path) -> usize {
        fs::read_dir(folder).map_or(0, Iterator::count)
    }

    #[test]
    fn the_mods_and_the_library_change_together() {
        let f = Fixture::new();
        f.copies().use_them(&f.store, &f.current, &f.next).unwrap();
        for record in f.store.load().unwrap().packages {
            assert_eq!(record.path.parent(), Some(f.next.packages().as_path()));
            assert_eq!(fs::read(record.path).unwrap().len(), 3);
        }
        assert!(!f.current.packages().exists());
        let saved = Storage::open(f.temp.path().join("data"), f.temp.path().join("cache"));
        assert_eq!(saved.chosen(), f.next.chosen());
    }

    #[test]
    fn the_saved_games_of_the_profiles_go_too() {
        let f = Fixture::new();
        let (old, new) = (f.current.ds_games(), f.next.ds_games());
        fs::create_dir_all(&old).unwrap();
        for (name, content) in [("days-1.sav", "mine"), ("days-1.nds", "copy of the ROM")] {
            fs::write(old.join(name), content).unwrap();
        }
        f.copies().use_them(&f.store, &f.current, &f.next).unwrap();
        assert_eq!(fs::read(new.join("days-1.sav")).unwrap(), b"mine");
        assert_eq!(files(&new), 1);
        assert!(!old.exists());

        // The same folder with another name keeps its files.
        assert!(copy_saved_games(&new, &new.join(".")).unwrap().is_empty());
    }

    #[test]
    fn a_failure_leaves_everything_as_it_was() {
        let f = Fixture::new();
        let before = f.store.load().unwrap();
        let stop = &mut |done, _| {
            if done == 0 {
                Ok(())
            } else {
                Err("stopped".to_owned())
            }
        };
        assert!(Copies::make(&before, &f.current, &f.next, stop).is_err());
        assert_eq!(files(&f.next.packages()), 0);

        // The library cannot be saved in a folder that is a file.
        let copies = f.copies();
        assert_eq!(files(&f.next.packages()), 2);
        let broken = f.temp.path().join("broken");
        fs::write(&broken, "file").unwrap();
        let store = LibraryStore::new(broken.join("library.json")).unwrap();
        assert!(copies.use_them(&store, &f.current, &f.next).is_err());
        assert_eq!(files(&f.next.packages()), 0);
        assert_eq!(files(&f.current.packages()), 2);
        assert_eq!(f.store.load().unwrap(), before);
    }

    #[test]
    fn a_failure_keeps_the_files_that_were_already_there() {
        let f = Fixture::new();
        fs::create_dir_all(f.next.packages()).unwrap();
        let there = f.next.packages().join("one.khmod");
        fs::write(&there, "one").unwrap();
        drop(f.copies());
        assert_eq!(files(&f.next.packages()), 1);
        assert_eq!(fs::read(there).unwrap(), b"one");
    }

    #[test]
    fn a_mod_deleted_during_the_copy_does_not_come_back() {
        let f = Fixture::new();
        let copies = f.copies();
        let mut library = f.store.load().unwrap();
        let key = library.packages[0].key.clone();
        library.remove_package(&key).unwrap();
        f.store.save(&library).unwrap();
        copies.use_them(&f.store, &f.current, &f.next).unwrap();
        assert_eq!(files(&f.next.packages()), 1);
    }

    #[test]
    fn a_copy_to_another_disk_is_complete() {
        let f = Fixture::new();
        let source = f.current.packages().join("one.khmod");
        let target = f.temp.path().join("copy.khmod");
        copy_file(&source, &target, 3, &mut |_| Ok(())).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"one");
        assert!(copy_file(&source, &target, 4, &mut |_| Ok(())).is_err());
        assert!(copy_file(&source, &target, 3, &mut |_| Err("stopped".into())).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"one");
    }

    #[test]
    fn only_folders_that_can_be_written_are_accepted() {
        let temp = tempfile::tempdir().unwrap();
        assert!(check_folder(temp.path().to_str().unwrap()).is_ok());
        for folder in ["mods", temp.path().join("missing").to_str().unwrap()] {
            assert!(check_folder(folder).is_err(), "{folder}");
        }
    }
}
