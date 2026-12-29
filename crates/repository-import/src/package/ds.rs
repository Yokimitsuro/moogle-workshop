//! The same mod for the DS game, where the files are in the ROM.

use moogle_product_catalog::{DAYS_DS, DS_EDITION};

use super::format::PackageVariant;
use super::operations::operations;
use super::sources::Sources;
use crate::manifest::NativeAsset;
use crate::ports::GAME_FILES;

/// The paths inside the ROM.
pub(super) fn targets(assets: &[NativeAsset]) -> Vec<String> {
    let targets = assets.iter().map(|asset| {
        let target = asset.target.strip_prefix(GAME_FILES);
        target.unwrap_or(&asset.target).to_owned()
    });
    targets.collect()
}

/// `targets` has one path for each of the assets.
pub(super) fn variant(
    mut assets: Vec<NativeAsset>,
    targets: Vec<String>,
    sources: &Sources,
) -> PackageVariant {
    for (asset, target) in assets.iter_mut().zip(targets) {
        asset.target = target;
    }
    let (operations, optional_groups) = operations(&assets, sources);
    PackageVariant {
        id: format!("{DAYS_DS}-repository-recipe"),
        games: vec![DAYS_DS.to_owned()],
        editions: vec![DS_EDITION.to_owned()],
        operations,
        optional_groups,
    }
}
