//! The game of a mod, and the collections that have several.

use moogle_product_catalog::{CODED_PORT, DAYS_PORT, DS_EDITION, MELODY, RECODED_DS};
use std::collections::BTreeSet;

use crate::error::ImportError;
use crate::manifest::LegacyManifest;

/// The game meant by one of the names authors use, such as `ddd` or `kh3d`.
pub fn known_game(name: &str) -> Option<&'static str> {
    map_game(name).ok().map(|(game, _)| game)
}

pub(crate) fn map_game(game: &str) -> Result<(&'static str, &'static str), ImportError> {
    match game.trim().to_ascii_lowercase().as_str() {
        "kh1" | "kh1-final-mix" => Ok(("kh1-final-mix", "pc-hd-1.5-2.5")),
        "kh2" | "kh2-final-mix" => Ok(("kh2-final-mix", "pc-hd-1.5-2.5")),
        "recom" | "com" | "kh-re-chain-of-memories" => {
            Ok(("kh-re-chain-of-memories", "pc-hd-1.5-2.5"))
        }
        "bbs" | "kh-birth-by-sleep-final-mix" => {
            Ok(("kh-birth-by-sleep-final-mix", "pc-hd-1.5-2.5"))
        }
        "ddd" | "kh3d" | "kh-dream-drop-distance-hd" => {
            Ok(("kh-dream-drop-distance-hd", "pc-hd-2.8"))
        }
        "kh0.2" | "kh02" | "kh-0.2-birth-by-sleep" => Ok(("kh-0.2-birth-by-sleep", "pc-hd-2.8")),
        "kh3" | "kh3-remind" => Ok(("kh3-remind", "pc-kh3-remind")),
        "khdays" | "kh-days" | "kh-358-2-days-port" => Ok((DAYS_PORT, "pc-days-port")),
        "khcoded" | "kh-coded" => Ok((CODED_PORT, "pc-coded-port")),
        "khmom" | "kh-mom" | "kh-melody-of-memory" => Ok((MELODY, "pc-melody-of-memory")),
        "khrecoded" | "kh-recoded" => Ok((RECODED_DS, DS_EDITION)),
        other => Err(ImportError::UnsupportedGame(other.to_owned())),
    }
}

/// The name that the authors write for a game in a `mod.yml`.
pub(crate) fn recipe_name(game: &str) -> Option<&'static str> {
    Some(match game {
        "kh1-final-mix" => "kh1",
        "kh2-final-mix" => "kh2",
        "kh-re-chain-of-memories" => "Recom",
        "kh-birth-by-sleep-final-mix" => "bbs",
        "kh-dream-drop-distance-hd" => "kh3d",
        "kh-0.2-birth-by-sleep" => "kh0.2",
        "kh3-remind" => "kh3",
        DAYS_PORT => "khdays",
        CODED_PORT => "khcoded",
        MELODY => "khmom",
        _ => return None,
    })
}

pub(crate) fn validate_collection_scope(
    manifest: &LegacyManifest,
) -> Result<Option<Vec<String>>, ImportError> {
    if !manifest.is_collection {
        if !manifest.collection_games.is_empty()
            || manifest.assets.iter().any(|asset| asset.game.is_some())
        {
            return Err(ImportError::Manifest(
                "Collection-only fields require isCollection: true.".into(),
            ));
        }
        return Ok(None);
    }
    if manifest.game.is_some() {
        return Err(ImportError::Manifest(
            "A collection manifest cannot also declare one top-level game.".into(),
        ));
    }
    if manifest.collection_games.is_empty() {
        return Err(ImportError::Manifest(
            "A collection manifest must declare collectionGames.".into(),
        ));
    }
    let mut games = Vec::new();
    let mut unique = BTreeSet::new();
    for declared in &manifest.collection_games {
        let (game, _) = map_game(declared)?;
        if !unique.insert(game) {
            return Err(ImportError::Manifest(
                "A collection game may only be declared once.".into(),
            ));
        }
        games.push(game.to_owned());
    }
    for asset in &manifest.assets {
        let Some(declared) = asset.game.as_deref() else {
            continue;
        };
        let (game, _) = map_game(declared)?;
        if !unique.contains(game) {
            return Err(ImportError::Manifest(format!(
                "Asset '{}' targets a game not listed in collectionGames.",
                asset.name
            )));
        }
    }
    Ok(Some(games))
}

pub(crate) fn resolve_manifest_game(
    manifest: &LegacyManifest,
    selected: Option<&str>,
) -> Result<(&'static str, &'static str), ImportError> {
    let Some(collection_games) = validate_collection_scope(manifest)? else {
        return resolve_game(manifest.game.as_deref(), selected);
    };
    let selected = selected.ok_or(ImportError::GameSelectionRequired)?;
    let selected = map_game(selected)?;
    if !collection_games.iter().any(|game| game == selected.0) {
        return Err(ImportError::CollectionGameMismatch {
            selected: selected.0.to_owned(),
        });
    }
    Ok(selected)
}

/// A collection for only one game is a mod of that game, so nobody has to choose it.
pub(crate) fn without_collection(
    mut manifest: LegacyManifest,
) -> Result<LegacyManifest, ImportError> {
    let [declared] = manifest.collection_games.as_slice() else {
        return Ok(manifest);
    };
    let declared = declared.clone();
    let Some(game) = known_game(&declared).filter(|_| manifest.is_collection) else {
        return Ok(manifest);
    };
    manifest = select_collection_game(manifest, game)?;
    manifest.game = Some(declared);
    Ok(manifest)
}

pub(crate) fn select_collection_game(
    mut manifest: LegacyManifest,
    selected: &str,
) -> Result<LegacyManifest, ImportError> {
    let Some(collection_games) = validate_collection_scope(&manifest)? else {
        return Ok(manifest);
    };
    if !collection_games.iter().any(|game| game == selected) {
        return Err(ImportError::CollectionGameMismatch {
            selected: selected.to_owned(),
        });
    }
    for asset in &mut manifest.assets {
        if let Some(game) = &mut asset.game {
            *game = map_game(game)?.0.to_owned();
        }
    }
    manifest
        .assets
        .retain(|asset| asset.game.as_deref().is_none_or(|game| game == selected));
    if manifest.assets.is_empty() {
        return Err(ImportError::EmptyCollectionGame);
    }
    manifest.game = Some(selected.to_owned());
    manifest.is_collection = false;
    manifest.collection_games.clear();
    for asset in &mut manifest.assets {
        asset.game = None;
    }
    Ok(manifest)
}

pub(crate) fn resolve_game(
    declared: Option<&str>,
    selected: Option<&str>,
) -> Result<(&'static str, &'static str), ImportError> {
    let declared = declared.and_then(|value| map_game(value).ok());
    let selected = selected.map(map_game).transpose()?;
    match (declared, selected) {
        (Some(declared), Some(selected)) if declared != selected => {
            Err(ImportError::GameMismatch {
                declared: declared.0.to_owned(),
                selected: selected.0.to_owned(),
            })
        }
        (Some(game), _) | (None, Some(game)) => Ok(game),
        (None, None) => Err(ImportError::GameSelectionRequired),
    }
}
