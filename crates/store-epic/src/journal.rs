//! Reads the list of the new Epic launcher. It adds a line for each change of a game, so only
//! the last line of each one counts.

use serde::Deserialize;
use std::path::Path;

use crate::manifest::{LauncherEntry, MetadataError, read_bytes};
use crate::report::DiscoveryLimits;

/// The name of that list. The old launcher has another one.
pub(crate) const NAME: &str = "installations.jsonl";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Change {
    installation_id: String,
    /// A removed game has no folder.
    #[serde(default)]
    dir: String,
    #[serde(default)]
    namespace: String,
    #[serde(default)]
    item_id: String,
    #[serde(default)]
    artifact_id: String,
    /// Without it, the game is still downloading for the first time.
    #[serde(default)]
    version: String,
}

pub(crate) fn read_journal(
    path: &Path,
    limits: &DiscoveryLimits,
) -> Result<Vec<LauncherEntry>, MetadataError> {
    let bytes = read_bytes(path, limits.max_manifest_bytes)?;
    let mut games: Vec<Change> = Vec::new();
    // The first line is about the file, and the last one can be half written.
    let lines = bytes.split(|byte| *byte == b'\n');
    for change in lines.filter_map(|line| serde_json::from_slice::<Change>(line).ok()) {
        let id = &change.installation_id;
        if let Some(game) = games.iter_mut().find(|game| game.installation_id == *id) {
            *game = change;
            continue;
        }
        games.push(change);
        if games.len() > limits.max_installations {
            return Err(MetadataError::TooManyInstallations {
                actual: games.len(),
                maximum: limits.max_installations,
            });
        }
    }
    games.retain(|game| !game.dir.is_empty() && !game.version.is_empty());
    let entry = |game: Change| {
        LauncherEntry::new(
            game.dir,
            game.namespace,
            game.item_id,
            game.artifact_id,
            game.version,
        )
    };
    Ok(games.into_iter().map(entry).collect())
}
