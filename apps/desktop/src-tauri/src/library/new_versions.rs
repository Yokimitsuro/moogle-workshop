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

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct NewVersions {
    outdated: Vec<OutdatedMod>,
    /// How many mods have a repository that did not answer. They still work, and the next time
    /// it is asked again.
    unanswered: usize,
}

/// Asks each repository only once, even when several mods come from it.
#[tauri::command]
pub(crate) async fn check_mod_versions(app: tauri::AppHandle) -> Result<NewVersions, String> {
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
        Ok(new_versions(mods, &latest_commits))
    })
    .await
    .map_err(|error| error.to_string())?
}

type AskRepositories<'a> = dyn Fn(&[String]) -> Vec<Option<String>> + 'a;

fn new_versions(mods: Vec<(OutdatedMod, Origin)>, ask: &AskRepositories<'_>) -> NewVersions {
    let repositories: BTreeSet<_> = mods.iter().map(|(_, origin)| origin.url.clone()).collect();
    let repositories = Vec::from_iter(repositories);
    let commits = ask(&repositories);
    let mut found = NewVersions {
        outdated: Vec::new(),
        unanswered: 0,
    };
    for (version, origin) in mods {
        let place = repositories.binary_search(&origin.url).ok();
        match place.and_then(|place| commits.get(place)?.as_ref()) {
            Some(latest) if latest.eq_ignore_ascii_case(&origin.commit) => {}
            Some(_) => found.outdated.push(version),
            None => found.unanswered += 1,
        }
    }
    found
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
        let found = new_versions(mods, &ask);
        let ids: Vec<_> = found.outdated.iter().map(|found| &found.id).collect();
        assert_eq!(ids, ["new-for-kh1", "new-for-kh2"]);
        assert_eq!(found.unanswered, 1);
        let nothing = new_versions(Vec::new(), &|_| Vec::new());
        assert!(nothing.outdated.is_empty() && nothing.unanswered == 0);
    }
}
