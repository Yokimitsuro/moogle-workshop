//! The mods of Kingdom Hearts III and 0.2 are PAK files. The game loads them next to its own, so
//! they replace nothing.

use moogle_adapter_unreal_pak::{TARGET_PREFIX, edition_for_game};

use super::sources::Sources;
use crate::error::ImportError;
use crate::manifest::{NativeAction, NativeAsset};

/// Other games stay as they are.
pub(super) fn place(game: &str, assets: &mut [NativeAsset]) -> Result<(), ImportError> {
    if edition_for_game(game).is_none() {
        return Ok(());
    }
    for asset in assets {
        asset.action = match &asset.action {
            NativeAction::Copy(source) if asset.package.is_none() && is_pak(source) => {
                NativeAction::AddPak(source.clone())
            }
            _ => return Err(ImportError::NotForThisGame(asset.target.clone())),
        };
    }
    Ok(())
}

pub(super) fn is_pak(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".pak")
}

/// Its digest is its name, so two mods with the same file share it.
pub(super) fn target(source: &str, sources: &Sources) -> String {
    format!("{TARGET_PREFIX}{}.pak", sources.content(source).sha256)
}
