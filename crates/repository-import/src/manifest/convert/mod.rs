//! Turns a `mod.yml` into the actions that we know how to do.

mod archives;
mod files;
mod images;
mod merge;
mod patches;

use std::collections::BTreeMap;

use super::actions::{NativeAction, NativeAsset};
use super::schema::{Asset, LegacyManifest};
use crate::error::ImportError;

fn invalid(message: &str) -> ImportError {
    ImportError::Manifest(message.to_owned())
}

impl LegacyManifest {
    /// Every change for the PC version. Fails when any part is not supported, so
    /// a mod is never imported halfway.
    pub fn native_assets(&self) -> Result<Vec<NativeAsset>, ImportError> {
        if let Some(method) = self.unsupported_methods().into_iter().next() {
            return Err(ImportError::UnsupportedMethod(method));
        }
        if let Some(blocker) = self.copy_blockers().into_iter().next() {
            return Err(ImportError::Manifest(blocker));
        }
        let mut result = Vec::<NativeAsset>::new();
        // For each target, its place in `result` and the last asset that changed it.
        let mut targets = BTreeMap::<(Option<String>, String), (usize, usize)>::new();
        for (index, asset) in self.assets.iter().enumerate() {
            if !asset.is_used() {
                continue;
            }
            let action = action(asset)?;
            let optional = asset
                .collection_optional
                .then(|| optional_group(asset, index + 1));
            for target in
                std::iter::once(&asset.name).chain(asset.multi.iter().map(|target| &target.name))
            {
                let key = (asset.package.clone(), target.to_ascii_lowercase());
                if let Some((place, last)) = targets.get_mut(&key) {
                    let previous = &mut result[*place];
                    // The same change twice, or a choice that the user has not made.
                    let is_repeated = *last == index || previous.optional != optional;
                    if previous.target == *target && is_repeated {
                        continue;
                    }
                    let merged = merge::merge(previous.action.clone(), action.clone())
                        .filter(|_| previous.target == *target)
                        .ok_or_else(|| {
                            ImportError::Manifest(format!(
                                "Duplicate or ambiguous target: {target}"
                            ))
                        })?;
                    previous.action = merged;
                    previous.target_is_optional &= asset.required;
                    *last = index;
                    continue;
                }
                targets.insert(key, (result.len(), index));
                result.push(NativeAsset {
                    target: target.clone(),
                    package: asset.package.clone(),
                    action: action.clone(),
                    target_is_optional: asset.required,
                    optional: optional.clone(),
                });
            }
        }
        if result.is_empty() {
            return Err(invalid("This mod.yml does not contain any assets for PC."));
        }
        Ok(result)
    }
}

/// Identifier and name of the option that turns this asset on.
fn optional_group(asset: &Asset, number: usize) -> (String, String) {
    let name = if asset.name.len() <= 256 {
        asset.name.clone()
    } else {
        format!("Optional asset {number}")
    };
    (format!("collection-option-{number:05}"), name)
}

fn action(asset: &Asset) -> Result<NativeAction, ImportError> {
    let sources = asset.source.as_slice();
    match asset.method.as_str() {
        "copy" => match sources {
            [source] => files::copy(source),
            _ => Err(ImportError::InvalidSourceCount(asset.name.clone())),
        },
        "bar" | "binarc" => archives::bar(sources, asset.motionset_type).map(NativeAction::Archive),
        "bbsarc" => archives::bbs_arc(sources).map(NativeAction::BbsArc),
        "listpatch" => patches::root_list(sources),
        "synthpatch" => patches::root_synthesis(sources),
        "kh1ardresource" => patches::kh1_ard(sources),
        "bdscript" => files::script(sources),
        "fac" => images::fac(sources),
        "imd" | "imgd" => images::imgd(sources),
        "imz" | "imgz" => images::imgz(sources),
        method => Err(ImportError::UnsupportedMethod(method.to_owned())),
    }
}
