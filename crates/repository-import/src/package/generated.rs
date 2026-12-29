//! Compiles the scripts and images that a recipe describes.

use moogle_formats_bar::{Replacement, Selector, rebuild_to_new_file};
use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::Path;

use crate::error::ImportError;
use crate::files::read_repository_file;
use crate::limits::MAX_SOURCE_BYTES;
use crate::manifest::{ArchiveTree, NativeAction, NativeAsset, NativeImageSource, NativeSelector};

/// Replaces every script and image of `assets` with a copy of its compiled file.
/// Returns those files by the name that the copies use.
pub(super) fn compile(
    root: &Path,
    assets: &mut [NativeAsset],
) -> Result<BTreeMap<String, Vec<u8>>, ImportError> {
    let mut compiler = Compiler {
        root,
        files: BTreeMap::new(),
    };
    for asset in assets {
        compiler.action(&mut asset.action)?;
    }
    Ok(compiler.files)
}

struct Compiler<'a> {
    root: &'a Path,
    files: BTreeMap<String, Vec<u8>>,
}

impl Compiler<'_> {
    fn action(&mut self, action: &mut NativeAction) -> Result<(), ImportError> {
        match action {
            NativeAction::BdScript(source) => {
                let bytes = self.script(source)?;
                *action = NativeAction::Copy(self.add("bdscript", bytes));
            }
            NativeAction::Imgd(source) => {
                let bytes = self.image(source)?;
                *action = NativeAction::Copy(self.add("imgd", bytes));
            }
            NativeAction::Fac(sources) => {
                let images = sources
                    .iter()
                    .map(|source| self.image(source))
                    .collect::<Result<Vec<_>, _>>()?;
                let bytes = moogle_formats_kh2_image::compile_fac(&images)?;
                *action = NativeAction::Copy(self.add("fac", bytes));
            }
            NativeAction::Imgz(images) => {
                for indexed in images {
                    let bytes = self.image(&indexed.image)?;
                    indexed.image.path = self.add("imgz", bytes);
                    indexed.image.swizzled = false;
                }
            }
            NativeAction::Archive(tree) | NativeAction::BbsArc(tree) => self.entries(tree)?,
            NativeAction::ChangedCopy { source, changes } => {
                self.entries(changes)?;
                let bytes = self.changed_archive(source, changes)?;
                *action = NativeAction::Copy(self.add("bar", bytes));
            }
            _ => {}
        }
        Ok(())
    }

    fn entries(&mut self, tree: &mut ArchiveTree) -> Result<(), ImportError> {
        tree.entries
            .iter_mut()
            .try_for_each(|entry| self.action(&mut entry.action))
    }

    /// A BAR of the mod with some of its files replaced.
    fn changed_archive(&self, source: &str, tree: &ArchiveTree) -> Result<Vec<u8>, ImportError> {
        let original = self.read(source)?;
        let mut replacements = Vec::with_capacity(tree.entries.len());
        for entry in &tree.entries {
            let NativeAction::Copy(content) = &entry.action else {
                return Err(ImportError::Manifest(format!(
                    "Only whole files can be changed inside '{source}'."
                )));
            };
            let selector = match &entry.selector {
                NativeSelector::Position(position) => Selector::Position(*position as usize),
                NativeSelector::Named { kind, name } => Selector::Named {
                    kind: *kind,
                    name: bar_name(name),
                },
                NativeSelector::Name(name) => {
                    return Err(ImportError::InvalidSourceCount(name.clone()));
                }
            };
            replacements.push(Replacement {
                selector,
                bytes: self.read(content)?,
                insert_if_missing: true,
            });
        }
        let folder = tempfile::tempdir()?;
        let output = folder.path().join("changed.bar");
        rebuild_to_new_file(
            &mut Cursor::new(&original),
            original.len() as u64,
            &output,
            &replacements,
            &|| false,
        )?;
        Ok(fs::read(output)?)
    }

    /// A file of the repository, or one that has been compiled before.
    fn read(&self, name: &str) -> Result<Vec<u8>, ImportError> {
        match self.files.get(name) {
            Some(bytes) => Ok(bytes.clone()),
            None => read_repository_file(self.root, name, MAX_SOURCE_BYTES),
        }
    }

    fn script(&self, source: &str) -> Result<Vec<u8>, ImportError> {
        let read = |path: &str| {
            let limit = moogle_formats_kh2_bdscript::MAX_SOURCE_BYTES as u64;
            read_repository_file(self.root, path, limit)
        };
        Ok(moogle_formats_kh2_bdscript::compile_bdscript(
            source,
            &read(source)?,
            |include| read(include).map_err(|error| error.to_string()),
            &|| false,
        )?)
    }

    fn image(&self, source: &NativeImageSource) -> Result<Vec<u8>, ImportError> {
        let limit = moogle_formats_kh2_image::MAX_SOURCE_BYTES as u64;
        let bytes = read_repository_file(self.root, &source.path, limit)?;
        Ok(moogle_formats_kh2_image::compile_imgd(
            &bytes,
            source.swizzled,
        )?)
    }

    /// The name starts with a character that no path of a repository can have.
    fn add(&mut self, kind: &str, bytes: Vec<u8>) -> String {
        let name = format!("\0{kind}:{:08}", self.files.len());
        self.files.insert(name.clone(), bytes);
        name
    }
}

/// The names inside a BAR have four letters, with zeros at the end of the short ones.
fn bar_name(name: &str) -> [u8; 4] {
    let mut letters = [0; 4];
    for (letter, byte) in letters.iter_mut().zip(name.bytes()) {
        *letter = byte;
    }
    letters
}
