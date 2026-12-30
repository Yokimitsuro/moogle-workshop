use crate::error::ArdResourceError;
use crate::replacements::Replacements;
use crate::table::{NAME_BYTES, resource_range};

pub const MAX_ARD_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_PATCH_BYTES: usize = 256 * 1024;

/// Applies one declarative resource-name patch while preserving every byte
/// outside the fixed-size resource table. Existing slots may be renamed but
/// cannot be inserted or removed.
pub fn patch_resource_names(
    input: &[u8],
    yaml: &[u8],
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<u8>, ArdResourceError> {
    if cancelled() {
        return Err(ArdResourceError::Cancelled);
    }
    if yaml.len() > MAX_PATCH_BYTES {
        return Err(ArdResourceError::Limit);
    }
    let range = resource_range(input)?;
    let replacements: Replacements = serde_yaml_ng::from_slice(yaml)
        .map_err(|error| ArdResourceError::Patch(error.to_string()))?;
    if replacements.0.is_empty() {
        return Err(ArdResourceError::Patch(
            "at least one replacement is required".into(),
        ));
    }
    let slots = range.len() / NAME_BYTES;
    let mut output = input.to_vec();
    for (index, name) in replacements.0 {
        if cancelled() {
            return Err(ArdResourceError::Cancelled);
        }
        if index >= slots {
            return Err(ArdResourceError::Patch(format!(
                "resource index {index} is outside the existing 0..{} range",
                slots - 1
            )));
        }
        if name.is_empty() {
            return Err(ArdResourceError::Patch(format!(
                "resource index {index} has an empty name"
            )));
        }
        if name.len() >= NAME_BYTES || !name.is_ascii() || name.as_bytes().contains(&0) {
            return Err(ArdResourceError::Patch(format!(
                "resource index {index} requires 1 to 31 non-NUL ASCII bytes"
            )));
        }
        let start = range.start + index * NAME_BYTES;
        output[start..start + NAME_BYTES].fill(0);
        output[start..start + name.len()].copy_from_slice(name.as_bytes());
    }
    if cancelled() {
        return Err(ArdResourceError::Cancelled);
    }
    Ok(output)
}
