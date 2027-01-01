//! The contents of a `mod.yml`.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

use super::motionset::LegacyMotionsetType;
use crate::seed::Seed;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LegacyManifest {
    /// The name of the repository when the author wrote none.
    #[serde(default)]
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
    #[serde(default)]
    pub preferences: Vec<Preference>,
    /// The large files, which are not in the repository.
    #[serde(default, deserialize_with = "downloads")]
    pub download: Vec<Download>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    /// What the player should know before importing it.
    #[serde(skip)]
    pub notes: Vec<String>,
    /// The mod of a port was made for the DS game, so it also works there.
    #[serde(skip)]
    pub is_also_for_ds: bool,
    /// Only the mods that Archipelago makes have it.
    #[serde(skip)]
    pub seed: Option<Seed>,
}

impl LegacyManifest {
    /// Every file of the repository that it names.
    pub fn file_names(&self) -> impl Iterator<Item = &str> {
        let sources = self.assets.iter().flat_map(|asset| &asset.source);
        let mut names = Vec::new();
        sources.for_each(|source| source.add_file_names(&mut names));
        names.into_iter().chain(self.logo.as_deref())
    }
}

/// Files of the last release of the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Download {
    /// Their name. A `*` is any text, such as the version.
    pub file: String,
    /// The name of a part that the player can turn on.
    pub option: Option<String>,
    /// Of the parts with the same group, the player can turn on only one.
    pub group: Option<String>,
}

/// The name of a file, or a list. In the list, each one can also be `file`, `option` and `group`.
fn downloads<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Download>, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Part {
        file: String,
        #[serde(default)]
        option: Option<String>,
        #[serde(default)]
        group: Option<String>,
    }
    let one = |value| match value {
        Value::String(file) => Ok(Download {
            file,
            option: None,
            group: None,
        }),
        value => serde_yaml_ng::from_value(value)
            .map(|part: Part| Download {
                file: part.file,
                option: part.option,
                group: part.group,
            })
            .map_err(|error| D::Error::custom(format!("download: {error}"))),
    };
    match Value::deserialize(deserializer)? {
        Value::Null => Ok(Vec::new()),
        Value::Sequence(values) => values.into_iter().map(one).collect(),
        value => Ok(vec![one(value)?]),
    }
}

/// Something that the user can choose, such as the color of a crown.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Preference {
    pub key: String,
    #[serde(default)]
    pub title: Option<String>,
    /// What is chosen at the start.
    #[serde(default, deserialize_with = "optional_text")]
    pub value: Option<String>,
}

/// The asset is only used when this value of a preference is chosen.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Condition {
    pub key: String,
    #[serde(default, deserialize_with = "optional_text")]
    pub value: Option<String>,
}

/// A value that can also be a number or `true`.
fn optional_text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::Null => None,
        Value::String(text) => Some(text),
        Value::Bool(value) => Some(value.to_string()),
        Value::Number(value) => Some(value.to_string()),
        _ => return Err(D::Error::custom("a preference value must be one text")),
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LegacyDependency {
    pub name: String,
    /// Its page, when it is not in GitHub.
    #[serde(skip)]
    pub url: Option<&'static str>,
    /// The player can take it out of a profile.
    #[serde(skip)]
    pub is_optional: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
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
    #[serde(default)]
    pub condition: Option<Condition>,
    // Authors also write these fields here, where they have no effect.
    #[serde(default, rename = "language")]
    pub _language: Option<String>,
    #[serde(default, rename = "isSwizzled")]
    pub _is_swizzled: bool,
    #[serde(default, rename = "index")]
    pub _index: Option<u32>,
    #[serde(default, rename = "type")]
    pub _kind: Option<String>,
    /// The part of the download with its files, when the player can turn it on.
    #[serde(skip)]
    pub part: Option<String>,
    /// Its file is in a part of the download that the player did not want.
    #[serde(skip)]
    pub is_left_out: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Asset {
    /// Puts one file of the mod in the game as it is.
    pub fn copy(target: String, source: String) -> Self {
        Self {
            name: target,
            method: "copy".to_owned(),
            source: vec![Source {
                name: source,
                ..Source::default()
            }],
            ..Self::default()
        }
    }

    /// Whether this change is made in the PC version.
    pub fn is_used(&self) -> bool {
        self.platform.as_deref() != Some("ps2") && !self.is_left_out && !self.has_japanese_scenes()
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

#[derive(Debug, Clone, Default, Deserialize)]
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

/// The position means nothing in the file of a copy, but some tools write it.
pub(super) const COPY_OPTIONS: &[SourceOption] = &[
    SourceOption::Type,
    SourceOption::Language,
    SourceOption::Index,
];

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

    fn add_file_names<'a>(&'a self, names: &mut Vec<&'a str>) {
        names.push(&self.name);
        names.extend(self.highdef.as_deref());
        for source in &self.source {
            source.add_file_names(names);
        }
    }

    pub fn has_type(&self, name: &str) -> bool {
        self.kind
            .as_deref()
            .is_some_and(|kind| kind.eq_ignore_ascii_case(name))
    }
}
