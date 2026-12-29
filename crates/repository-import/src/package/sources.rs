//! The files that go into a package, with their size and digest.

use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::format::PackageContent;
use super::paks::is_pak;
use crate::error::ImportError;
use crate::files::{hash_file, repository_path, safe_virtual_path};
use crate::limits::{MAX_SOURCE_BYTES, MAX_TOTAL_BYTES};
use crate::manifest::{NativeAction, NativeAsset};
use crate::prepared::ImportProgress;

pub(super) struct SourceFile {
    pub data: SourceData,
    /// Name inside the package.
    pub package_path: String,
    size: u64,
    sha256: String,
}

pub(super) enum SourceData {
    Repository(PathBuf),
    Generated(Vec<u8>),
}

/// Files by the name that the recipe gives them.
pub(super) struct Sources {
    files: BTreeMap<String, SourceFile>,
    total_size: u64,
}

impl Sources {
    pub fn collect(
        root: &Path,
        assets: &[NativeAsset],
        generated: BTreeMap<String, Vec<u8>>,
        progress: ImportProgress<'_>,
    ) -> Result<Self, ImportError> {
        let mut declared = BTreeSet::new();
        for asset in assets {
            add_source_names(&asset.action, &mut declared);
        }
        let total = Some(declared.len() as u64);
        progress("hashing", 0, total);
        let mut sources = Self {
            files: BTreeMap::new(),
            total_size: 0,
        };
        for (name, bytes) in generated {
            let size = bytes.len() as u64;
            let sha256 = format!("{:x}", Sha256::digest(&bytes));
            sources.add(name, SourceData::Generated(bytes), size, sha256)?;
        }
        let mut unique = BTreeSet::new();
        for name in declared {
            if sources.files.contains_key(&name) {
                continue;
            }
            safe_virtual_path(&name)?;
            // Two names that only differ in capitals are the same file on Windows.
            if !unique.insert(name.to_ascii_lowercase()) {
                return Err(ImportError::UnsafePath(name));
            }
            let (path, size) = repository_file(root, &name)?;
            let sha256 = hash_file(&path, &name)?;
            sources.add(name, SourceData::Repository(path), size, sha256)?;
            progress("hashing", sources.files.len() as u64, total);
        }
        Ok(sources)
    }

    fn add(
        &mut self,
        name: String,
        data: SourceData,
        size: u64,
        sha256: String,
    ) -> Result<(), ImportError> {
        self.total_size = self
            .total_size
            .checked_add(size)
            .filter(|total| *total <= MAX_TOTAL_BYTES)
            .ok_or(ImportError::TooLarge)?;
        // The games that load PAK files need the extension.
        let extension = if is_pak(&name) { "pak" } else { "bin" };
        let file = SourceFile {
            data,
            package_path: format!("content/source/{:08}.{extension}", self.files.len()),
            size,
            sha256,
        };
        self.files.insert(name, file);
        Ok(())
    }

    pub fn files(&self) -> impl ExactSizeIterator<Item = &SourceFile> {
        self.files.values()
    }

    /// `name` must be one of the names in the assets.
    pub fn content(&self, name: &str) -> PackageContent {
        let file = &self.files[name];
        PackageContent {
            source: file.package_path.clone(),
            size: file.size,
            sha256: file.sha256.clone(),
        }
    }

    pub fn contents(&self, names: &[String]) -> Vec<PackageContent> {
        names.iter().map(|name| self.content(name)).collect()
    }
}

fn repository_file(root: &Path, name: &str) -> Result<(PathBuf, u64), ImportError> {
    let path = repository_path(root, name);
    let metadata =
        fs::symlink_metadata(&path).map_err(|_| ImportError::MissingSource(name.to_owned()))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(ImportError::UnsupportedFile(name.to_owned()));
    }
    let path = path.canonicalize()?;
    if !path.starts_with(root) {
        return Err(ImportError::UnsafePath(name.to_owned()));
    }
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err(ImportError::TooLarge);
    }
    Ok((path, metadata.len()))
}

fn add_source_names(action: &NativeAction, output: &mut BTreeSet<String>) {
    match action {
        NativeAction::Copy(source)
        | NativeAction::AddPak(source)
        | NativeAction::BdScript(source)
        | NativeAction::SpawnPoint { source } => {
            output.insert(source.clone());
        }
        NativeAction::ListPatch { sources, .. }
        | NativeAction::MessagePatch { sources, .. }
        | NativeAction::RootListPatch { sources, .. }
        | NativeAction::AreaDataScript { sources }
        | NativeAction::SynthesisPatch { sources, .. }
        | NativeAction::Kh1ArdResource { sources } => output.extend(sources.iter().cloned()),
        NativeAction::Imgd(image) => {
            output.insert(image.path.clone());
        }
        NativeAction::Fac(images) => {
            output.extend(images.iter().map(|image| image.path.clone()));
        }
        NativeAction::Imgz(images) => {
            output.extend(images.iter().map(|indexed| indexed.image.path.clone()));
        }
        NativeAction::Archive(tree) | NativeAction::BbsArc(tree) => {
            for entry in &tree.entries {
                add_source_names(&entry.action, output);
            }
        }
        // It has been compiled before.
        NativeAction::ChangedCopy { .. } | NativeAction::CopyOriginal(_) => {}
    }
}
