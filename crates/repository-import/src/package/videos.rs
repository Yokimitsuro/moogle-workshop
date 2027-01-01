//! The videos of the HD collections. They are loose files, outside the packages of the games.

use moogle_adapter_pc::video_path;

use crate::error::ImportError;
use crate::manifest::{NativeAction, NativeAsset};

/// Gives each video its usual name, without the folder of the store or the language.
pub(super) fn place(game: &str, assets: &mut [NativeAsset]) -> Result<(), ImportError> {
    for asset in assets {
        let Some(video) = video_path(game, &asset.target) else {
            continue;
        };
        if asset.package.is_some() || !matches!(asset.action, NativeAction::Copy(_)) {
            return Err(ImportError::NotForThisGame(asset.target.clone()));
        }
        asset.target = video;
    }
    Ok(())
}
