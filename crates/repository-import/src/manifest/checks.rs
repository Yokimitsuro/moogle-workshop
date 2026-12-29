//! What a recipe contains and which parts of it are not supported.

use std::collections::BTreeSet;

use super::schema::{Asset, COPY_OPTIONS, LegacyManifest, Source};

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
        self.assets.iter().filter(|asset| asset.is_used())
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

    /// Whether a copy has several files. A file can only be replaced by one, the first.
    pub fn has_extra_files(&self) -> bool {
        self.pc_assets()
            .any(|asset| asset.method == "copy" && asset.source.len() > 1)
    }

    /// Reasons why the files of this recipe cannot be copied.
    pub fn copy_blockers(&self) -> Vec<String> {
        let mut issues = BTreeSet::new();
        for asset in self.pc_assets() {
            if !asset.extra.is_empty() || asset.multi.iter().any(|target| !target.extra.is_empty())
            {
                issues.insert("The mod declares asset options that are not supported yet.");
            }
            let one_file = asset
                .source
                .first()
                .is_some_and(|source| source.is_file_with(COPY_OPTIONS));
            if asset.method == "copy" && !one_file {
                issues.insert(
                    "A copy requires exactly one source file without nested transformations.",
                );
            }
        }
        issues.into_iter().map(str::to_owned).collect()
    }
}
