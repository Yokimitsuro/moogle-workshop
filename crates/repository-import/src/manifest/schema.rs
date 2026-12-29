//! The contents of a `mod.yml`.

use serde::Deserialize;
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

use super::motionset::LegacyMotionsetType;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LegacyManifest {
    pub title: String,
    #[serde(default)]
    pub specifications: Option<u32>,
    #[serde(default)]
    pub original_author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub game: Option<String>,
    #[serde(default)]
    pub is_collection: bool,
    #[serde(default)]
    pub collection_games: Vec<String>,
    #[serde(default)]
    pub dependencies: Option<Vec<LegacyDependency>>,
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LegacyDependency {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Asset {
    pub name: String,
    pub method: String,
    pub source: Vec<Source>,
    #[serde(default)]
    pub multi: Vec<Destination>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub package: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub game: Option<String>,
    #[serde(default, rename = "motionsetType")]
    pub motionset_type: Option<LegacyMotionsetType>,
    #[serde(default, rename = "collectionOptional")]
    pub collection_optional: bool,
    // Authors also write these fields here, where they have no effect.
    #[serde(default, rename = "language")]
    pub _language: Option<String>,
    #[serde(default, rename = "isSwizzled")]
    pub _is_swizzled: bool,
    #[serde(default, rename = "index")]
    pub _index: Option<u32>,
    #[serde(default, rename = "type")]
    pub _kind: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Asset {
    /// Whether this change is made in the PC version.
    pub fn is_used(&self) -> bool {
        self.platform.as_deref() != Some("ps2") && !self.has_japanese_scenes()
    }

    /// The letters of the Japanese scenes are not documented, so these files are left as
    /// they are. Only the Japanese version of the game reads them.
    pub fn has_japanese_scenes(&self) -> bool {
        fn uses_scene_letters(source: &Source) -> bool {
            let is_scene = |language: &str| language.eq_ignore_ascii_case("je");
            source.language.as_deref().is_some_and(is_scene)
                || source.source.iter().any(uses_scene_letters)
        }
        std::iter::once(&self.name)
            .chain(self.multi.iter().map(|target| &target.name))
            .all(|target| target.to_ascii_lowercase().starts_with("msg/jp/"))
            && self.source.iter().any(uses_scene_letters)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Destination {
    pub name: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Source {
    /// Empty when an archive entry is chosen by its position.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub index: Option<u32>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub source: Vec<Source>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default, rename = "isSwizzled")]
    pub is_swizzled: bool,
    #[serde(default)]
    pub highdef: Option<String>,
    #[serde(default, rename = "motionsetType")]
    pub motionset_type: Option<LegacyMotionsetType>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Fields that only some of the source files may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SourceOption {
    Index,
    Type,
    Language,
    Swizzled,
}

impl Source {
    /// Whether this is the path of one file, with no other fields than `allowed`.
    pub(super) fn is_file_with(&self, allowed: &[SourceOption]) -> bool {
        let valid = |used: bool, option| !used || allowed.contains(&option);
        !self.name.is_empty()
            && self.method.is_none()
            && self.source.is_empty()
            && self.extra.is_empty()
            && valid(self.index.is_some(), SourceOption::Index)
            && valid(self.kind.is_some(), SourceOption::Type)
            && valid(self.language.is_some(), SourceOption::Language)
            && valid(self.is_swizzled, SourceOption::Swizzled)
    }

    pub(super) fn has_type(&self, name: &str) -> bool {
        self.kind
            .as_deref()
            .is_some_and(|kind| kind.eq_ignore_ascii_case(name))
    }
}
