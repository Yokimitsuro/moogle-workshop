//! Brings the last version of a mod that is already installed. Only the files that the installed
//! version does not have are downloaded.

use git2::{ObjectType, Oid, Repository, TreeWalkMode, TreeWalkResult};
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_source_download::{DownloadError, GitHub, LastVersion};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::{Builder as TempBuilder, NamedTempFile};

use crate::address::review_repository_url;
use crate::archive::normalized_archive_name;
use crate::error::ImportError;
use crate::files::{read_repository_file, repository_path};
use crate::git::{inspect_repository_with_progress, report_transfer};
use crate::limits::{MAX_MANIFEST_BYTES, MAX_OBJECTS};
use crate::manifest::parse;
use crate::ports;
use crate::prepared::{ImportProgress, PreparedRepository};
use crate::presentation::usual_pictures;
use crate::review::prepare_checkout;

const FOLDER: i32 = 0o040_000;
const FILE: i32 = 0o100_000;
const KIND: i32 = 0o170_000;

/// Where the parts of the new version come from. They are Git packs.
pub(crate) trait Server {
    fn commit(&self) -> &str;
    fn download_names(&self, output: &mut dyn Write) -> Result<(), DownloadError>;
    fn download_files(&self, ids: &[String], output: &mut dyn Write) -> Result<(), DownloadError>;
}

impl Server for LastVersion {
    fn commit(&self) -> &str {
        self.commit()
    }

    fn download_names(&self, output: &mut dyn Write) -> Result<(), DownloadError> {
        self.download_names(output)
    }

    fn download_files(&self, ids: &[String], output: &mut dyn Write) -> Result<(), DownloadError> {
        self.download_files(ids, output)
    }
}

/// Downloads the last version of a repository. `installed` are the packages of the same mod that
/// the player already has.
pub fn inspect_new_version(
    input: &str,
    installed: &[PathBuf],
    staging_dir: &Path,
    progress: ImportProgress<'_>,
) -> Result<PreparedRepository, ImportError> {
    if !installed.is_empty()
        && let Ok(repository) = inspect_changes(input, installed, staging_dir, progress)
    {
        return Ok(repository);
    }
    // Not all the servers accept it, and Git can always download everything.
    inspect_repository_with_progress(input, staging_dir, progress)
}

fn inspect_changes(
    input: &str,
    installed: &[PathBuf],
    staging_dir: &Path,
    progress: ImportProgress<'_>,
) -> Result<PreparedRepository, ImportError> {
    progress("connecting", 0, None);
    let url = review_repository_url(input)?;
    fs::create_dir_all(staging_dir)?;
    let folder = |prefix| TempBuilder::new().prefix(prefix).tempdir_in(staging_dir);
    let (checkout, work) = (folder("repository-")?, folder("update-")?);
    let version = LastVersion::find(url.as_str())?;
    build(&version, installed, work.path(), checkout.path(), progress)?;
    let commit = version.commit().to_owned();
    prepare_checkout(checkout, url, commit, &GitHub::default(), progress)
}

/// Leaves in `folder` the files that the mod uses. `work` is for temporary files.
pub(crate) fn build(
    server: &dyn Server,
    installed: &[PathBuf],
    work: &Path,
    folder: &Path,
    progress: ImportProgress<'_>,
) -> Result<(), ImportError> {
    let objects = Repository::init_bare(work.join("objects"))?;
    // The names and the recipe are too small to show how they advance.
    let no_progress: ImportProgress<'_> = &|_, _, _| {};
    receive(&objects, no_progress, |pack| server.download_names(pack))?;
    let mut version = NewVersion {
        server,
        folder,
        missing: list_files(&objects, server.commit())?,
        objects,
    };
    for package in installed {
        version.reuse(package, work, progress)?;
    }
    version.download(no_progress, |path| path.eq_ignore_ascii_case("mod.yml"))?;
    match used_files(folder)? {
        Some(used) => version.download(progress, |path| used.contains(&path.to_lowercase())),
        None => version.download(progress, |_| true),
    }
}

struct NewVersion<'a> {
    server: &'a dyn Server,
    folder: &'a Path,
    objects: Repository,
    /// Several files can have the same contents.
    missing: BTreeMap<Oid, Vec<String>>,
}

impl NewVersion<'_> {
    /// Takes the files that did not change from an installed package.
    fn reuse(
        &mut self,
        package: &Path,
        work: &Path,
        progress: ImportProgress<'_>,
    ) -> Result<(), ImportError> {
        let package = ModPackage::open(package, &PackageLimits::default())?;
        let files: Vec<_> = package.files().collect();
        let total = Some(files.len() as u64);
        let mut report = |done| {
            progress("hashing", done as u64, total);
            true
        };
        let missing = &self.missing;
        let copies =
            moogle_parallel::map(&files, &mut report, |file, _| -> Result<_, ImportError> {
                let mut copy = NamedTempFile::new_in(work)?;
                package.copy_file_to(file, &mut copy)?;
                let copy = copy.into_temp_path();
                let id = Oid::hash_file(ObjectType::Blob, &copy)?;
                Ok(missing.contains_key(&id).then_some((id, copy)))
            });
        let copies = copies.map_err(|failure| match failure {
            moogle_parallel::Failure::Task(error) => error,
            moogle_parallel::Failure::Cancelled => unreachable!("the progress never cancels"),
        })?;
        for (id, copy) in copies.into_iter().flatten() {
            if let Some(paths) = self.missing.remove(&id) {
                self.save(&paths, |path| fs::rename(&copy, path))?;
            }
        }
        Ok(())
    }

    fn download(
        &mut self,
        progress: ImportProgress<'_>,
        is_wanted: impl Fn(&str) -> bool,
    ) -> Result<(), ImportError> {
        let is_wanted = |paths: &Vec<String>| paths.iter().any(|path| is_wanted(path));
        let files = self.missing.iter().filter(|(_, paths)| is_wanted(paths));
        let ids: Vec<_> = files.map(|(id, _)| *id).collect();
        if ids.is_empty() {
            return Ok(());
        }
        let names: Vec<_> = ids.iter().map(Oid::to_string).collect();
        receive(&self.objects, progress, |pack| {
            self.server.download_files(&names, pack)
        })?;
        for id in ids {
            let paths = self.missing.remove(&id).unwrap_or_default();
            let contents = self.objects.find_blob(id)?;
            self.save(&paths, |path| fs::write(path, contents.content()))?;
        }
        Ok(())
    }

    /// Writes a file, and copies it to the other places where it also is.
    fn save(
        &self,
        paths: &[String],
        write: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> Result<(), ImportError> {
        let paths: Vec<_> = paths
            .iter()
            .map(|path| repository_path(self.folder, path))
            .collect();
        for folder in paths.iter().filter_map(|path| path.parent()) {
            fs::create_dir_all(folder)?;
        }
        let Some((first, others)) = paths.split_first() else {
            return Ok(());
        };
        write(first)?;
        for other in others {
            fs::copy(first, other)?;
        }
        Ok(())
    }
}

/// Keeps in `objects` what `download` writes.
fn receive(
    objects: &Repository,
    progress: ImportProgress<'_>,
    download: impl FnOnce(&mut dyn Write) -> Result<(), DownloadError>,
) -> Result<(), ImportError> {
    // Git only counts the bytes that it downloads by itself.
    let bytes = Cell::new(0);
    let store = objects.odb()?;
    let mut pack = store.packwriter()?;
    pack.progress(|stats| report_transfer(&stats, bytes.get(), progress));
    download(&mut Counter {
        output: &mut pack,
        bytes: &bytes,
    })?;
    pack.commit()?;
    Ok(())
}

struct Counter<'a, W> {
    output: &'a mut W,
    bytes: &'a Cell<u64>,
}

impl<W: Write> Write for Counter<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.bytes.set(self.bytes.get() + bytes.len() as u64);
        self.output.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.output.flush()
    }
}

/// The files of a commit. Fails when there is anything that is not a normal file.
fn list_files(
    objects: &Repository,
    commit: &str,
) -> Result<BTreeMap<Oid, Vec<String>>, ImportError> {
    let commit = objects.find_commit(Oid::from_str(commit)?)?;
    let mut files = BTreeMap::<_, Vec<_>>::new();
    let mut names = BTreeSet::new();
    let mut problem = None;
    let mut add = |folder: &str, entry: &git2::TreeEntry<'_>| {
        let name = entry.name().unwrap_or_default();
        let path = normalized_archive_name(&format!("{folder}{name}"))?;
        match entry.filemode() & KIND {
            FOLDER => return Ok(()),
            FILE if path != ".gitmodules" => (),
            FILE => return Err(ImportError::Submodules),
            _ => return Err(ImportError::UnsupportedFile(path)),
        }
        if !names.insert(path.to_lowercase()) {
            return Err(ImportError::ArchivePathCollision(path));
        }
        if names.len() > MAX_OBJECTS {
            return Err(ImportError::TooLarge);
        }
        files.entry(entry.id()).or_default().push(path);
        Ok(())
    };
    let walked = commit
        .tree()?
        .walk(TreeWalkMode::PreOrder, |folder, entry| {
            match add(folder, entry) {
                Ok(()) => TreeWalkResult::Ok,
                Err(error) => {
                    problem = Some(error);
                    TreeWalkResult::Abort
                }
            }
        });
    match problem {
        Some(error) => Err(error),
        None => Ok(walked.map(|()| files)?),
    }
}

/// The files that the mod names in its `mod.yml`, in lowercase. `None` when all of them can
/// matter.
fn used_files(folder: &Path) -> Result<Option<BTreeSet<String>>, ImportError> {
    let recipe = match read_repository_file(folder, "mod.yml", MAX_MANIFEST_BYTES) {
        Ok(recipe) => recipe,
        Err(ImportError::MissingSource(_)) => return Ok(None),
        Err(error) => return Err(error),
    };
    if !matches!(ports::read_manifest(folder), Ok(None)) {
        return Ok(None);
    }
    let manifest = parse(&recipe)?;
    let files = manifest.file_names().map(str::to_owned);
    let files = files.chain(usual_pictures());
    Ok(Some(files.map(|name| name.to_lowercase()).collect()))
}
