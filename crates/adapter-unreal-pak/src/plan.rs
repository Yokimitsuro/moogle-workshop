//! Checks that a plan only adds PAK files.

use moogle_domain::{AssetTarget, ContentRef, InstallationId, PatchAction, PatchPlan};
use std::collections::BTreeSet;

use crate::error::{Error, Result};

/// The mods use this folder for their files, with the digest as the name.
pub const TARGET_PREFIX: &str = "unreal-pak/";
const MAX_PAK_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_PAKS: usize = 4_096;

/// The files that the plan adds, in order.
pub(crate) fn paks(plan: &PatchPlan, installation: InstallationId) -> Result<Vec<&ContentRef>> {
    if plan.installation() != installation {
        return Err(Error::Invalid("plan belongs to a different installation"));
    }
    let operations = plan.operations();
    if operations.is_empty() || operations.len() > MAX_PAKS {
        return Err(Error::Invalid("PAK operation count"));
    }
    let mut targets = BTreeSet::new();
    let mut paks = Vec::with_capacity(operations.len());
    for operation in operations {
        let AssetTarget::Path(target) = &operation.target else {
            return Err(Error::Unsupported(format!("{:?}", operation.target)));
        };
        let pak = pak(target.as_str(), &operation.action)
            .filter(|pak| targets.insert(pak.digest))
            .ok_or_else(|| Error::Unsupported(target.to_string()))?;
        paks.push(pak);
    }
    Ok(paks)
}

fn pak<'a>(target: &str, action: &'a PatchAction) -> Option<&'a ContentRef> {
    let digest = target.strip_prefix(TARGET_PREFIX)?.strip_suffix(".pak")?;
    let PatchAction::Add(content) = action else {
        return None;
    };
    let source = content.path.as_str().to_ascii_lowercase();
    let is_pak = (1..=MAX_PAK_BYTES).contains(&content.size)
        && source.ends_with(".pak")
        && content.digest.to_hex().eq_ignore_ascii_case(digest);
    is_pak.then_some(content)
}
