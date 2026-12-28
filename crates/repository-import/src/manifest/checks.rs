//! What a recipe contains and which parts of it are not supported.

use std::collections::BTreeSet;

use super::schema::{Asset, LegacyManifest, Source, SourceOption};

/// Methods that work both on a file and on an entry of an archive.
const METHODS: [&str; 11] = [
    "copy",
    "bar",
    "binarc",
    "listpatch",
    "synthpatch",
    "bdscript",
    "imd",
    "imgd",
    "fac",
    "imz",
    "imgz",
];

impl LegacyManifest {
    pub(super) fn pc_assets(&self) -> impl Iterator<Item = &Asset> {
        self.assets.iter().filter(|asset| asset.applies_to_pc())
    }

    pub fn target_paths(&self) -> Vec<String> {
        self.pc_assets()
            .flat_map(|asset| {
                std::iter::once(asset.name.clone())
                    .chain(asset.multi.iter().map(|target| target.name.clone()))
            })
            .collect()
    }

    pub fn unsupported_methods(&self) -> BTreeSet<String> {
        fn visit(source: &Source, result: &mut BTreeSet<String>) {
            if let Some(method) = &source.method
                && !METHODS.contains(&method.as_str())
                && !matches!(
                    method.as_str(),
                    "kh2msg" | "spawnpoint" | "areadatascript" | "bbsarc"
                )
            {
                result.insert(method.clone());
            }
            for child in &source.source {
                visit(child, result);
            }
        }
        let mut result = BTreeSet::new();
        for asset in self.pc_assets() {
            if !METHODS.contains(&asset.method.as_str())
                && !matches!(asset.method.as_str(), "kh1ardresource" | "bbsarc")
            {
                result.insert(asset.method.clone());
            }
            for source in &asset.source {
                visit(source, &mut result);
            }
        }
        result
    }

    /// Reasons why the files of this recipe cannot be copied.
    pub fn copy_blockers(&self) -> Vec<String> {
        let mut issues = BTreeSet::new();
        for asset in self.pc_assets() {
            if !asset.extra.is_empty() || asset.multi.iter().any(|target| !target.extra.is_empty())
            {
                issues.insert("The mod declares asset options that are not supported yet.");
            }
            let one_file = matches!(
                asset.source.as_slice(),
                [source] if source.is_file_with(&[SourceOption::Type, SourceOption::Language])
            );
            if asset.method == "copy" && !one_file {
                issues.insert(
                    "A copy requires exactly one source file without nested transformations.",
                );
            }
        }
        issues.into_iter().map(str::to_owned).collect()
    }
}
