//! Compiles the scripts and images that a recipe describes.

use std::collections::BTreeMap;
use std::path::Path;

use crate::error::ImportError;
use crate::files::read_repository_file;
use crate::manifest::{NativeAction, NativeAsset, NativeImageSource};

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
            NativeAction::Archive(tree) | NativeAction::BbsArc(tree) => {
                for entry in &mut tree.entries {
                    self.action(&mut entry.action)?;
                }
            }
            _ => {}
        }
        Ok(())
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
