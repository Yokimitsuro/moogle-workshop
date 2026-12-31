//! The changes that the user can turn on.

use super::invalid;
use crate::error::ImportError;
use crate::manifest::schema::{Asset, Condition, LegacyManifest};
use crate::release::version_mark;

pub(crate) const MAX_OPTION_NAME: usize = 64;

/// Identifier and name of the option that turns an asset on. `None` when it is always used.
/// `number` is the place of the asset in the recipe.
pub(super) fn option_of(
    manifest: &LegacyManifest,
    asset: &Asset,
    number: usize,
) -> Result<Option<(String, String)>, ImportError> {
    if let Some(condition) = &asset.condition {
        return preference(manifest, condition);
    }
    if let Some(part) = &asset.part {
        // The mark keeps apart the names with the same letters.
        let mark = version_mark(part);
        return Ok(Some((format!("download-{mark}"), part.clone())));
    }
    Ok(asset.collection_optional.then(|| {
        let name = if asset.name.len() <= 256 {
            asset.name.clone()
        } else {
            format!("Optional asset {number}")
        };
        (format!("collection-option-{number:05}"), name)
    }))
}

/// The value that a preference has at the start is always used, and the rest are options that
/// replace it.
fn preference(
    manifest: &LegacyManifest,
    condition: &Condition,
) -> Result<Option<(String, String)>, ImportError> {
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
    let id = value
        .bytes()
        .map(|byte| match byte.to_ascii_lowercase() {
            byte if byte.is_ascii_alphanumeric() => char::from(byte),
            _ => '-',
        })
        .collect::<String>();
    let name = if is_switch(&initial, &value) {
        title.to_owned()
    } else {
        format!("{title}: {value}")
    };
    let name = name.chars().take(MAX_OPTION_NAME).collect();
    Ok(Some((format!("preference-{:03}-{id}", number + 1), name)))
}

/// Whether the preference is only on or off. Its title is enough to know what it does.
fn is_switch(initial: &str, value: &str) -> bool {
    let is_one_of =
        |text: &str, words: &[&str]| words.iter().any(|word| text.eq_ignore_ascii_case(word));
    is_one_of(initial, &["", "no", "none", "off", "false", "disabled"])
        && is_one_of(value, &["yes", "on", "true", "enabled"])
}
