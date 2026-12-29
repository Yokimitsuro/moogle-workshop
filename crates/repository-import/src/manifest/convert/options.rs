//! The changes that the user can turn on.

use super::invalid;
use crate::error::ImportError;
use crate::manifest::schema::{Asset, Condition, LegacyManifest};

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
    if text(&preference.value).eq_ignore_ascii_case(&value) {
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
    let name = format!("{title}: {value}").chars().take(64).collect();
    Ok(Some((format!("preference-{:03}-{id}", number + 1), name)))
}
