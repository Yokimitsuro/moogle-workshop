//! Which mods have a newer version in their repository.

use moogle_source_download::latest_commits;
use serde::Serialize;
use std::collections::BTreeSet;

use super::origin::{Origin, origin_of};
use super::store::app_library_store;

/// A mod of the library that is not the last version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct OutdatedMod {
    id: String,
    version: String,
}

/// Asks each repository only once, even when several mods come from it. The ones that do not
/// answer are left out: the mod still works, and the next time it is asked again.
#[tauri::command]
pub(crate) async fn outdated_mods(app: tauri::AppHandle) -> Result<Vec<OutdatedMod>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let library = app_library_store(&app)?
            .load()
            .map_err(|error| error.to_string())?;
        let mods: Vec<_> = library
            .packages
            .iter()
            .filter_map(|record| {
                let found = OutdatedMod {
                    id: record.key.mod_id.to_string(),
                    version: record.key.version.to_string(),
                };
                Some((found, origin_of(record)?))
            })
            .collect();
        Ok(outdated(mods, &latest_commits))
    })
    .await
    .map_err(|error| error.to_string())?
}

type AskRepositories<'a> = dyn Fn(&[String]) -> Vec<Option<String>> + 'a;

fn outdated(mods: Vec<(OutdatedMod, Origin)>, ask: &AskRepositories<'_>) -> Vec<OutdatedMod> {
    let repositories: BTreeSet<_> = mods.iter().map(|(_, origin)| origin.url.clone()).collect();
    let repositories = Vec::from_iter(repositories);
    let commits = ask(&repositories);
    mods.into_iter()
        .filter(|(_, origin)| {
            let place = repositories.binary_search(&origin.url).ok();
            let latest = place.and_then(|place| commits.get(place)?.as_ref());
            latest.is_some_and(|latest| !latest.eq_ignore_ascii_case(&origin.commit))
        })
        .map(|(found, _)| found)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_mods_with_another_commit_are_outdated() {
        let found = |id: &str, url: &str, commit: char| {
            let outdated = OutdatedMod {
                id: id.to_owned(),
                version: "0.0.0+git.a".to_owned(),
            };
            let origin = Origin {
                url: format!("https://git.example/{url}"),
                commit: commit.to_string().repeat(40),
                game: "kh1-final-mix".to_owned(),
            };
            (outdated, origin)
        };
        let mods = vec![
            found("new-for-kh1", "two-games", 'a'),
            found("same", "same", 'a'),
            found("new-for-kh2", "two-games", 'a'),
            found("no-answer", "deleted", 'a'),
        ];
        let ask = |repositories: &[String]| {
            assert_eq!(repositories.len(), 3);
            let answer = |url: &String| match url.rsplit('/').next().unwrap() {
                "two-games" => Some("b".repeat(40)),
                "same" => Some("A".repeat(40)),
                _ => None,
            };
            repositories.iter().map(answer).collect()
        };
        let ids: Vec<_> = outdated(mods, &ask)
            .into_iter()
            .map(|found| found.id)
            .collect();
        assert_eq!(ids, ["new-for-kh1", "new-for-kh2"]);
        assert!(outdated(Vec::new(), &|_| Vec::new()).is_empty());
    }
}
