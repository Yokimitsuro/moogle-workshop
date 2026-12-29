//! New versions that only download what changes.

use git2::build::TreeUpdateBuilder;
use git2::{FileMode, Oid, Signature, TreeWalkMode, TreeWalkResult};
use moogle_source_download::DownloadError;
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use tempfile::TempDir;

use super::fixture::Repository;
use crate::error::ImportError;
use crate::update::{Server, build};

const RECIPE: &str = "title: Voices\ngame: kh2\nassets:\n- name: a.bin\n  method: copy\n  source:\n  - name: files/same.bin\n";

/// A repository on the disk that answers like a server.
struct LocalServer {
    folder: TempDir,
    repository: git2::Repository,
    commit: String,
    /// The files that were downloaded.
    asked: RefCell<Vec<String>>,
}

impl LocalServer {
    fn new(files: &[(&str, &str)]) -> Self {
        let files = files
            .iter()
            .map(|(path, contents)| (*path, *contents, FileMode::Blob));
        Self::with_modes(files.collect())
    }

    fn with_modes(files: Vec<(&str, &str, FileMode)>) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let repository = git2::Repository::init_bare(folder.path().join("server")).unwrap();
        let mut tree = TreeUpdateBuilder::new();
        for (path, contents, mode) in files {
            let id = match mode {
                FileMode::Commit => Oid::from_str(&"1".repeat(40)).unwrap(),
                _ => repository.blob(contents.as_bytes()).unwrap(),
            };
            tree.upsert(path, id, mode);
        }
        let commit = {
            let empty = repository.treebuilder(None).unwrap().write().unwrap();
            let empty = repository.find_tree(empty).unwrap();
            let tree = tree.create_updated(&repository, &empty).unwrap();
            let tree = repository.find_tree(tree).unwrap();
            let author = Signature::now("Author", "author@example.org").unwrap();
            let commit = repository.commit(None, &author, &author, "Mod", &tree, &[]);
            commit.unwrap().to_string()
        };
        Self {
            folder,
            repository,
            commit,
            asked: RefCell::default(),
        }
    }

    fn send(&self, ids: &[Oid], output: &mut dyn Write) -> Result<(), DownloadError> {
        let mut pack = self.repository.packbuilder().unwrap();
        for id in ids {
            pack.insert_object(*id, None).unwrap();
        }
        let mut bytes = git2::Buf::new();
        pack.write_buf(&mut bytes).unwrap();
        Ok(output.write_all(&bytes)?)
    }

    /// Updates a mod, and returns its new files and the contents that were downloaded.
    fn update(&self, installed: &[PathBuf]) -> Result<(Vec<String>, Vec<String>), ImportError> {
        let work = tempfile::tempdir_in(self.folder.path()).unwrap();
        let folder = tempfile::tempdir_in(self.folder.path()).unwrap();
        let received = Cell::new(0);
        let progress = |stage: &str, bytes: u64, _| {
            if stage == "receiving" {
                received.set(received.get().max(bytes));
            }
        };
        build(self, installed, work.path(), folder.path(), &progress)?;
        let commit = Oid::from_str(&self.commit).unwrap();
        let tree = self.repository.find_commit(commit).unwrap().tree().unwrap();
        let mut files = Vec::new();
        tree.walk(TreeWalkMode::PreOrder, |parent, entry| {
            let path = format!("{parent}{}", entry.name().unwrap());
            if let Ok(contents) = fs::read(folder.path().join(&path)) {
                let blob = self.repository.find_blob(entry.id()).unwrap();
                assert_eq!(contents, blob.content(), "{path}");
                files.push(path);
            }
            TreeWalkResult::Ok
        })
        .unwrap();
        let downloaded = self.asked.take();
        // The recipe is so small that it does not show how it advances.
        let has_progress = downloaded.iter().any(|contents| contents != RECIPE);
        assert_eq!(received.get() > 0, has_progress);
        Ok((files, downloaded))
    }
}

impl Server for LocalServer {
    fn commit(&self) -> &str {
        &self.commit
    }

    fn download_names(&self, output: &mut dyn Write) -> Result<(), DownloadError> {
        let commit = Oid::from_str(&self.commit).unwrap();
        let tree = self.repository.find_commit(commit).unwrap().tree().unwrap();
        let mut ids = vec![commit, tree.id()];
        tree.walk(TreeWalkMode::PreOrder, |_, entry| {
            if entry.kind() == Some(git2::ObjectType::Tree) {
                ids.push(entry.id());
            }
            TreeWalkResult::Ok
        })
        .unwrap();
        self.send(&ids, output)
    }

    fn download_files(&self, ids: &[String], output: &mut dyn Write) -> Result<(), DownloadError> {
        let ids: Vec<_> = ids.iter().map(|id| Oid::from_str(id).unwrap()).collect();
        for id in &ids {
            let blob = self.repository.find_blob(*id).unwrap();
            let text = String::from_utf8(blob.content().to_vec()).unwrap();
            self.asked.borrow_mut().push(text);
        }
        self.send(&ids, output)
    }
}

/// The package of a mod with one file.
fn installed() -> (Repository, PathBuf) {
    let repository = Repository::new(RECIPE).file("files/same.bin", "same contents");
    let package = repository.import(None).unwrap().package_path;
    (repository, package)
}

#[test]
fn only_the_new_files_that_the_mod_uses_are_downloaded() {
    let (_repository, package) = installed();
    let recipe = "title: Voices\ngame: kh2\nassets:\n- name: a.bin\n  method: copy\n  source:\n  - name: moved/Same.bin\n- name: b.bin\n  method: copy\n  source:\n  - name: files\\NEW.bin\n";
    let server = LocalServer::new(&[
        ("mod.yml", recipe),
        ("moved/Same.bin", "same contents"),
        ("copy/of/same.bin", "same contents"),
        ("files/new.bin", "new contents"),
        ("icon.png", "a picture"),
        ("README.md", "only for the page of the mod"),
    ]);
    let (files, mut downloaded) = server.update(&[package]).unwrap();
    assert_eq!(
        files,
        [
            "copy/of/same.bin",
            "files/new.bin",
            "icon.png",
            "mod.yml",
            "moved/Same.bin"
        ]
    );
    assert_eq!(downloaded.remove(0), recipe);
    downloaded.sort();
    assert_eq!(downloaded, ["a picture", "new contents"]);
}

#[test]
fn nothing_is_downloaded_twice() {
    let (_repository, package) = installed();
    let server = LocalServer::new(&[("mod.yml", RECIPE), ("files/same.bin", "same contents")]);
    let (files, downloaded) = server.update(&[package]).unwrap();
    assert_eq!(files, ["files/same.bin", "mod.yml"]);
    assert_eq!(downloaded, [RECIPE]);
}

#[test]
fn all_the_files_of_a_mod_without_a_recipe_can_matter() {
    let (_repository, package) = installed();
    let server = LocalServer::new(&[("README.md", "text"), ("missions/one.ini", "mission")]);
    let (files, downloaded) = server.update(&[package]).unwrap();
    assert_eq!(files, ["README.md", "missions/one.ini"]);
    assert_eq!(downloaded.len(), 2);
}

#[test]
fn a_repository_with_strange_files_is_not_updated_like_this() {
    let update = |files| LocalServer::with_modes(files).update(&[]);
    let recipe = ("mod.yml", RECIPE, FileMode::Blob);
    for (path, mode) in [
        ("files/same.bin", FileMode::Link),
        ("other", FileMode::Commit),
        ("MOD.yml", FileMode::Blob),
        ("nul.txt", FileMode::Blob),
        ("a:b", FileMode::Blob),
        (".gitmodules", FileMode::Blob),
    ] {
        assert!(
            update(vec![recipe, (path, "text", mode)]).is_err(),
            "{path}"
        );
    }
    let program = ("files/same.bin", "text", FileMode::BlobExecutable);
    assert!(update(vec![recipe, program]).is_ok());
}
