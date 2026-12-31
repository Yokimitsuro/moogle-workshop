//! The changes that the user can turn on.

use super::invalid;
use crate::error::ImportError;
use crate::manifest::schema::{Asset, Condition, LegacyManifest};
use crate::release::version_mark;

pub(crate) const MAX_OPTION_NAME: usize = 64;

/// Something that the user can turn on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AssetOption {
    pub id: String,
    pub name: String,
    /// Only one of the options with the same group can be on.
    pub group: Option<String>,
}

/// The option that turns an asset on. `None` when it is always used.
/// `number` is the place of the asset in the recipe.
pub(super) fn option_of(
    manifest: &LegacyManifest,
    asset: &Asset,
    number: usize,
) -> Result<Option<AssetOption>, ImportError> {
    if let Some(condition) = &asset.condition {
        return preference(manifest, condition);
    }
    if let Some(part) = &asset.part {
        return Ok(Some(AssetOption {
            id: download_option(part),
            name: part.clone(),
            group: manifest.group_of(part).map(str::to_owned),
        }));
    }
    Ok(asset.collection_optional.then(|| {
        let name = if asset.name.len() <= 256 {
            asset.name.clone()
        } else {
            format!("Optional asset {number}")
        };
        AssetOption {
            id: format!("collection-option-{number:05}"),
            name,
            group: None,
        }
    }))
}

/// The identifier of an option whose files are in a release.
pub(crate) fn download_option(name: &str) -> String {
    // The mark keeps apart the names with the same letters.
    format!("download-{}", version_mark(name))
}

impl LegacyManifest {
    /// The group of a part that is downloaded.
    pub fn group_of(&self, part: &str) -> Option<&str> {
        let mut parts = self.download.iter();
        let download = parts.find(|wanted| wanted.option.as_deref() == Some(part))?;
        download.group.as_deref()
    }

    /// The options of its preferences.
    pub fn preference_options(&self) -> Vec<AssetOption> {
        let mut options = Vec::new();
        let assets = self.assets.iter().filter(|asset| asset.is_used());
        for condition in assets.filter_map(|asset| asset.condition.as_ref()) {
            if let Ok(Some(option)) = preference(self, condition)
                && !options.contains(&option)
            {
                options.push(option);
            }
        }
        options
    }
}

/// The value that a preference has at the start is always used, and the rest are options that
/// replace it.
fn preference(
    manifest: &LegacyManifest,
    condition: &Condition,
) -> Result<Option<AssetOption>, ImportError> {
    let key = &condition.key;
    let (number, preference) = manifest
        .preferences
        .iter()
        .enumerate()
        .find(|(_, preference)| preference.key == *key)
        .ok_or_else(|| invalid("A condition uses a preference that the mod does not have."))?;
    let text = |value: &Option<String>| value.as_deref().unwrap_or_default().trim().to_owned();
    let value = text(&condition.value);
    let initial = text(&preference.value);
    if initial.eq_ignore_ascii_case(&value) {
        return Ok(None);
    }
    let title = preference.title.as_deref().unwrap_or(key).trim();
    let mut id = value
        .bytes()
        .map(|byte| match byte.to_ascii_lowercase() {
            byte if byte.is_ascii_alphanumeric() => char::from(byte),
            _ => '-',
        })
        .collect::<String>();
    // The names in Japanese would all be the same.
    if !id.is_empty() && id.bytes().all(|byte| byte == b'-') {
        id = version_mark(&value);
    }
    let short = |text: &str| text.chars().take(MAX_OPTION_NAME).collect::<String>();
    // A preference has only one value, so its values exclude each other.
    let (name, group) = if is_switch(&initial, &value) {
        (short(title), None)
    } else {
        (short(&value), Some(short(title)))
    };
    Ok(Some(AssetOption {
        id: format!("preference-{:03}-{id}", number + 1),
        name,
        group,
    }))
}

/// Whether the preference is only on or off. Its title is enough to know what it does.
fn is_switch(initial: &str, value: &str) -> bool {
    let is_one_of =
        |text: &str, words: &[&str]| words.iter().any(|word| text.eq_ignore_ascii_case(word));
    is_one_of(initial, &["", "no", "none", "off", "false", "disabled"])
        && is_one_of(value, &["yes", "on", "true", "enabled"])
}
