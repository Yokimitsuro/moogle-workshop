//! Small repositories in temporary folders.

use moogle_domain::{ArchiveRecipe, PatchAction};
use moogle_mod_package::{ModPackage, PackageLimits};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use tempfile::TempDir;
use url::Url;
use zip::ZipArchive;
use zip::write::SimpleFileOptions;

use crate::error::ImportError;
use crate::package::translate_checkout;
use crate::prepared::RepositoryImport;

/// A repository and the folder for its packages.
pub(super) struct Repository {
    checkout: TempDir,
    output: TempDir,
    url: Url,
}

impl Repository {
    pub fn new(manifest: &str) -> Self {
        Self::folder().file("mod.yml", manifest)
    }

    /// Without any file.
    pub fn folder() -> Self {
        Self {
            checkout: tempfile::tempdir().unwrap(),
            output: tempfile::tempdir().unwrap(),
            url: Url::parse("https://example.org/author/mod").unwrap(),
        }
    }

    pub fn file(self, path: &str, contents: impl AsRef<[u8]>) -> Self {
        let path = self.checkout.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
        self
    }

    pub fn published_at(self, url: &str) -> Self {
        let url = Url::parse(url).unwrap();
        Self { url, ..self }
    }

    pub fn import(&self, game: Option<&str>) -> Result<RepositoryImport, ImportError> {
        translate_checkout(
            self.checkout.path(),
            &self.url,
            "0123456789abcdef",
            self.output.path(),
            game,
            &|_, _, _| {},
        )
    }

    pub fn package(&self, game: Option<&str>) -> ModPackage {
        open_package(&self.import(game).unwrap().package_path)
    }

    /// Whether nothing has been written for this repository.
    pub fn has_no_packages(&self) -> bool {
        fs::read_dir(self.output.path()).unwrap().next().is_none()
    }
}

/// Opens a package and checks all its files.
pub(super) fn open_package(path: &Path) -> ModPackage {
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    package
}

pub(super) fn first_action(package: &ModPackage) -> PatchAction {
    package.manifest().variants[0].operations[0].action(&package.manifest().id)
}

pub(super) fn archive_recipe(package: &ModPackage) -> ArchiveRecipe {
    match first_action(package) {
        PatchAction::Transform(recipe) => recipe,
        action => panic!("expected an archive, found {action:?}"),
    }
}

pub(super) fn write_legacy_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let file = File::create(path).unwrap();
    let mut archive = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);
    for (name, bytes) in entries {
        archive.start_file(*name, options).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap();
}

/// The contents of one file of a package.
pub(super) fn packaged_file(path: &Path, name: &str) -> Vec<u8> {
    let mut archive = ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut contents = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut contents)
        .unwrap();
    contents
}

/// A picture with one pixel.
pub(super) fn synthetic_rgba_png() -> Vec<u8> {
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[10, 20, 30, 255]).unwrap();
    }
    output
}
