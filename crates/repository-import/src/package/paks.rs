//! The mods of Kingdom Hearts III and 0.2 are PAK files. The game loads them next to its own, so
//! they replace nothing. Only the videos are loose files.

use moogle_adapter_unreal_pak::{TARGET_PREFIX, edition_for_game, movie_path};

use super::sources::Sources;
use crate::error::ImportError;
use crate::files::is_pak;
use crate::manifest::{NativeAction, NativeAsset};

/// Other games stay as they are.
pub(super) fn place(game: &str, assets: &mut [NativeAsset]) -> Result<(), ImportError> {
    if edition_for_game(game).is_none() {
        return Ok(());
    }
    for asset in assets {
        let NativeAction::Copy(source) = &asset.action else {
            return Err(ImportError::NotForThisGame(asset.target.clone()));
        };
        if asset.package.is_none() && is_pak(source) {
            asset.action = NativeAction::AddPak(source.clone());
        } else {
            asset.target = movie_path(game, &asset.target)
                .filter(|_| asset.package.is_none())
                .ok_or_else(|| ImportError::NotForThisGame(asset.target.clone()))?;
        }
    }
    Ok(())
}

/// Its digest is its name, so two mods with the same file share it.
pub(super) fn target(source: &str, sources: &Sources) -> String {
    format!("{TARGET_PREFIX}{}.pak", sources.content(source).sha256)
}
