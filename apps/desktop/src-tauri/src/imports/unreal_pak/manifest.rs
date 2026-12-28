//! The manifest of a mod that only has PAK files.

use moogle_adapter_unreal_pak::{BBS_02_GAME, KH3_GAME, TARGET_PREFIX, edition_for_game};
use serde::Serialize;

use super::review::PakSourceReview;

#[derive(Serialize)]
struct Manifest {
    format_version: u32,
    id: String,
    name: String,
    version: String,
    authors: Vec<String>,
    description: String,
    variants: Vec<Variant>,
}

#[derive(Serialize)]
struct Variant {
    id: String,
    games: Vec<String>,
    editions: Vec<String>,
    operations: Vec<Operation>,
}

#[derive(Serialize)]
struct Operation {
    kind: String,
    target: Target,
    source: String,
    size: u64,
    sha256: String,
}

#[derive(Serialize)]
struct Target {
    path: String,
}

/// Where a PAK is inside the mod.
pub(super) fn pak_path(index: usize) -> String {
    format!("content/paks/{index:03}.pak")
}

/// A short name for the game, for file names. Only two games use PAK files.
pub(super) fn game_tag(game: &str) -> Result<&'static str, String> {
    match game {
        BBS_02_GAME => Ok("bbs02"),
        KH3_GAME => Ok("kh3"),
        _ => Err(UNSUPPORTED.into()),
    }
}

const UNSUPPORTED: &str =
    "Unreal PAK imports currently support Birth by Sleep 0.2 and KINGDOM HEARTS III only.";

pub(super) fn manifest(review: &PakSourceReview, game: &str) -> Result<String, String> {
    let tag = game_tag(game)?;
    let edition = edition_for_game(game).ok_or(UNSUPPORTED)?;
    let operations = review
        .files
        .iter()
        .enumerate()
        .map(|(index, file)| Operation {
            kind: "add".into(),
            target: Target {
                path: format!("{TARGET_PREFIX}{}.pak", file.sha256),
            },
            source: pak_path(index),
            size: file.size,
            sha256: file.sha256.clone(),
        })
        .collect();
    let manifest = Manifest {
        format_version: 1,
        id: format!("external.unreal-pak.{tag}.{}", &review.source_sha256[..32]),
        name: review.title.clone(),
        version: format!("0.0.0+sha.{}", &review.source_sha256[..16]),
        authors: vec!["External source".into()],
        description: if review.files.len() == 1 {
            "Opaque Unreal Engine patch package imported from a user-selected source.".into()
        } else {
            format!(
                "Opaque Unreal Engine patch bundle containing {} PAK files.",
                review.files.len()
            )
        },
        variants: vec![Variant {
            id: "unreal-pak".into(),
            games: vec![game.into()],
            editions: vec![edition.into()],
            operations,
        }],
    };
    toml::to_string(&manifest).map_err(|error| error.to_string())
}
