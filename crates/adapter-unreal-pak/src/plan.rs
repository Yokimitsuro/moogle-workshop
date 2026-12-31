//! Checks that a plan only has PAK files and videos.

use moogle_domain::{AssetTarget, ContentRef, InstallPath, InstallationId, PatchAction, PatchPlan};
use std::collections::{BTreeMap, BTreeSet};
use std::path::MAIN_SEPARATOR_STR;

use crate::error::{Error, Result};
use crate::games::movie_path;

/// The mods use this folder for their files, with the digest as the name.
pub const TARGET_PREFIX: &str = "unreal-pak/";
const MAX_PAK_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_FILES: usize = 4_096;

/// What a plan puts in the game.
pub(crate) struct Files<'a> {
    /// The game loads them in this order.
    pub(crate) paks: Vec<&'a ContentRef>,
    /// Each one with its place.
    pub(crate) movies: Vec<(InstallPath, &'a ContentRef)>,
}

pub(crate) fn files<'a>(
    game: &str,
    plan: &'a PatchPlan,
    installation: InstallationId,
) -> Result<Files<'a>> {
    if plan.installation() != installation {
        return Err(Error::Invalid("plan belongs to a different installation"));
    }
    let operations = plan.operations();
    if operations.is_empty() || operations.len() > MAX_FILES {
        return Err(Error::Invalid("PAK operation count"));
    }
    let mut targets = BTreeSet::new();
    let mut paks = Vec::new();
    let mut movies = BTreeMap::new();
    for operation in operations {
        let AssetTarget::Path(target) = &operation.target else {
            return Err(Error::Unsupported(format!("{:?}", operation.target)));
        };
        if let Some(movie) = movie(game, target.as_str(), &operation.action) {
            // If two mods have the same one, the last of them wins.
            let (place, content) = movie?;
            let key = target.as_str().to_ascii_lowercase();
            movies.insert(key, (place, content));
            continue;
        }
        let pak = pak(target.as_str(), &operation.action)
            .filter(|pak| targets.insert(pak.digest))
            .ok_or_else(|| Error::Unsupported(target.to_string()))?;
        paks.push(pak);
    }
    let movies = movies.into_values().collect();
    Ok(Files { paks, movies })
}

fn movie<'a>(
    game: &str,
    target: &str,
    action: &'a PatchAction,
) -> Option<Result<(InstallPath, &'a ContentRef)>> {
    let place = movie_path(game, target).filter(|place| place.eq_ignore_ascii_case(target))?;
    let (PatchAction::Add(content) | PatchAction::Replace(content)) = action else {
        return None;
    };
    let place = InstallPath::new(place.replace('/', MAIN_SEPARATOR_STR));
    let place = place.map_err(|_| Error::Unsupported(target.to_owned()));
    Some(place.map(|place| (place, content)))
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
