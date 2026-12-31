//! Turns a `mod.yml` into the actions that we know how to do.

mod archives;
mod files;
mod images;
mod merge;
mod options;
mod patches;

pub(super) use options::MAX_OPTION_NAME;
pub(crate) use options::{AssetOption, download_option};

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
        // For each option and target, its place in `result` and the last asset that changed it.
        let mut targets = BTreeMap::<_, (usize, usize)>::new();
        for (index, asset) in self.assets.iter().enumerate() {
            if !asset.is_used() {
                continue;
            }
            let action = action(asset)?;
            let optional = options::option_of(self, asset, index + 1)?;
            for target in
                std::iter::once(&asset.name).chain(asset.multi.iter().map(|target| &target.name))
            {
                let option = optional.as_ref().map(|option| option.id.clone());
                let key = (option, asset.package.clone(), target.to_ascii_lowercase());
                if let Some((place, last)) = targets.get_mut(&key) {
                    let previous = &mut result[*place];
                    if previous.target == *target && *last == index {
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

fn action(asset: &Asset) -> Result<NativeAction, ImportError> {
    let sources = asset.source.as_slice();
    match asset.method.as_str() {
        "copy" => match sources {
            [source, ..] => files::copy(source),
            [] => Err(ImportError::InvalidSourceCount(asset.name.clone())),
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
