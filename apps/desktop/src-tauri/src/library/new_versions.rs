//! Which mods have a newer version in their repository.

use moogle_repository_import::version_mark;
use moogle_source_download::{GitHub, latest_commits, repository_name};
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
        Ok(new_versions(mods, &latest_commits, &latest_releases))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Gives something of each repository, or nothing when it did not answer.
type AskRepositories<'a> = dyn Fn(&[String]) -> Vec<Option<String>> + 'a;

struct Answers {
    repositories: Vec<String>,
    answers: Vec<Option<String>>,
}

impl Answers {
    fn ask<'a>(origins: impl Iterator<Item = &'a Origin>, ask: &AskRepositories<'_>) -> Self {
        let repositories: BTreeSet<_> = origins.map(|origin| origin.url.clone()).collect();
        let repositories = Vec::from_iter(repositories);
        let answers = ask(&repositories);
        Self {
            repositories,
            answers,
        }
    }

    fn of(&self, origin: &Origin) -> Option<&str> {
        let place = self.repositories.binary_search(&origin.url).ok()?;
        self.answers.get(place)?.as_deref()
    }
}

/// The names of the last releases on GitHub.
fn latest_releases(repositories: &[String]) -> Vec<Option<String>> {
    std::thread::scope(|scope| {
        let ask = |url: &String| {
            let repository = repository_name(url)?;
            GitHub::last_version(&repository).ok()?
        };
        let asking = repositories.iter().map(|url| scope.spawn(move || ask(url)));
        let asking: Vec<_> = asking.collect();
        let answers = asking.into_iter().map(|answer| answer.join());
        answers.map(Result::unwrap_or_default).collect()
    })
}

/// The mark of the release with the large files of a mod. Most of the mods do not have it.
fn release_mark(version: &str) -> Option<&str> {
    version.split_once("+git.")?.1.split('.').nth(1)
}

fn new_versions(
    mods: Vec<(OutdatedMod, Origin)>,
    ask_commits: &AskRepositories<'_>,
    ask_releases: &AskRepositories<'_>,
) -> NewVersions {
    let commits = Answers::ask(mods.iter().map(|(_, origin)| origin), ask_commits);
    let with_release = mods
        .iter()
        .filter(|(version, _)| release_mark(&version.version).is_some());
    let releases = Answers::ask(with_release.map(|(_, origin)| origin), ask_releases);
    let mut found = NewVersions {
        outdated: Vec::new(),
        unanswered: 0,
    };
    for (version, origin) in mods {
        let same_commit = commits
            .of(&origin)
            .map(|latest| latest.eq_ignore_ascii_case(&origin.commit));
        let same_release = match release_mark(&version.version) {
            Some(mark) => releases
                .of(&origin)
                .map(|latest| version_mark(latest) == mark),
            None => Some(true),
        };
        match (same_commit, same_release) {
            (Some(true), Some(true)) => {}
            (Some(false), _) | (_, Some(false)) => found.outdated.push(version),
            _ => found.unanswered += 1,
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
        let found = new_versions(mods, &ask, &|_| Vec::new());
        let ids: Vec<_> = found.outdated.iter().map(|found| &found.id).collect();
        assert_eq!(ids, ["new-for-kh1", "new-for-kh2"]);
        assert_eq!(found.unanswered, 1);
        let nothing = new_versions(Vec::new(), &|_| Vec::new(), &|_| Vec::new());
        assert!(nothing.outdated.is_empty() && nothing.unanswered == 0);
    }

    #[test]
    fn a_new_release_is_also_a_new_version() {
        let found = |name: &str, release: &str| {
            let version = OutdatedMod {
                id: name.to_owned(),
                version: format!("0.0.0+git.a.{}.0123abcd", version_mark(release)),
            };
            let origin = Origin {
                url: format!("https://github.com/Aqua/{name}"),
                commit: "a".repeat(40),
                game: "kh3".to_owned(),
            };
            (version, origin)
        };
        let mods = vec![found("New", "v1"), found("Same", "v2"), found("Lost", "v1")];
        let commits = |urls: &[String]| vec![Some("a".repeat(40)); urls.len()];
        let releases = |urls: &[String]| {
            let answer = |url: &String| (!url.ends_with("Lost")).then(|| "v2".to_owned());
            urls.iter().map(answer).collect()
        };
        let found = new_versions(mods, &commits, &releases);
        let ids: Vec<_> = found.outdated.iter().map(|found| &found.id).collect();
        assert_eq!(ids, ["New"]);
        assert_eq!(found.unanswered, 1);
    }
}
