//! Finds repositories by their topics.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use super::topics::{Games, games_of};
use super::{Result, body, checked_repository, get};

const PAGE_SIZE: usize = 100;
/// Without an account GitHub answers ten searches a minute. Asking for every repository
/// and sorting them here takes fewer searches than asking for each game.
pub(crate) const MAX_SEARCHES: usize = 10;
const MAX_LISTING_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Deserialize)]
pub(crate) struct SearchPage {
    total_count: usize,
    #[serde(default)]
    incomplete_results: bool,
    items: Vec<Repository>,
}

#[derive(Deserialize)]
struct Repository {
    full_name: String,
    description: Option<String>,
    #[serde(default)]
    topics: Vec<String>,
    #[serde(default)]
    stargazers_count: u64,
    pushed_at: Option<String>,
}

/// What every card shows of a repository.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Listed {
    /// `Owner/Name` on GitHub.
    pub(crate) repository: String,
    description: Option<String>,
    pub(crate) games: BTreeSet<&'static str>,
    stars: u64,
    updated_at: Option<String>,
    #[serde(skip)]
    pub(crate) accepts_mods: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) repositories: Vec<Listed>,
    /// False when GitHub has more than one load may ask for.
    pub(crate) complete: bool,
}

type Search<'a> = dyn Fn(&str, usize) -> Result<SearchPage> + Sync + 'a;

pub(crate) fn search(topic: &str, page: usize) -> Result<SearchPage> {
    let response = get(&format!(
        "https://api.github.com/search/repositories?q=topic:{topic}&sort=stars&order=desc&per_page={PAGE_SIZE}&page={page}"
    ))?;
    let bytes = body(response, MAX_LISTING_BYTES)?;
    serde_json::from_slice(&bytes).map_err(|error| format!("Unexpected GitHub answer: {error}"))
}

/// The repositories with a topic and a game. Each topic says how many pages to ask for at once:
/// GitHub is slow, so they are not requested one after another.
pub(crate) fn find(topics: &[(&'static str, usize)], search: &Search<'_>) -> Result<Found> {
    let first = topics
        .iter()
        .flat_map(|&(topic, pages)| (1..=pages).map(move |page| (topic, page)))
        .collect::<Vec<_>>();
    let mut pages = fetch(&first, search)?;
    let missing = topics
        .iter()
        .flat_map(|&(topic, asked)| {
            let total = first
                .iter()
                .zip(&pages)
                .filter(|((own, _), _)| *own == topic)
                .map(|(_, page)| page.total_count)
                .max()
                .unwrap_or_default();
            (asked + 1..=total.div_ceil(PAGE_SIZE)).map(move |page| (topic, page))
        })
        .collect::<Vec<_>>();
    let allowed = missing.len().min(MAX_SEARCHES - first.len());
    pages.extend(fetch(&missing[..allowed], search)?);

    let complete = allowed == missing.len() && !pages.iter().any(|page| page.incomplete_results);
    // A repository can carry several topics, and one can move between pages meanwhile.
    let repositories = pages
        .into_iter()
        .flat_map(|page| page.items)
        .filter_map(listed)
        .map(|item| (item.repository.to_lowercase(), item))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect();
    Ok(Found {
        repositories,
        complete,
    })
}

fn fetch(searches: &[(&'static str, usize)], search: &Search<'_>) -> Result<Vec<SearchPage>> {
    std::thread::scope(|scope| {
        let running = searches
            .iter()
            .map(|&(topic, page)| scope.spawn(move || search(topic, page)))
            .collect::<Vec<_>>();
        running
            .into_iter()
            .map(|thread| {
                thread
                    .join()
                    .map_err(|_| "The catalog search stopped".to_owned())?
            })
            .collect()
    })
}

fn listed(repository: Repository) -> Option<Listed> {
    let Games { all, accept_mods } = games_of(&repository.topics);
    if all.is_empty() || checked_repository(&repository.full_name).is_err() {
        return None;
    }
    Some(Listed {
        repository: repository.full_name,
        description: repository
            .description
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty()),
        games: all,
        stars: repository.stargazers_count,
        updated_at: repository.pushed_at,
        accepts_mods: accept_mods,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;

    const TOPIC: &str = "moogle-workshop";
    const OTHER_TOPIC: &str = "another-topic";

    pub(crate) fn repository(name: &str, topics: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "full_name": name, "description": "  Text  ", "topics": topics,
            "stargazers_count": 3, "pushed_at": "2026-12-27T23:53:15Z", "private": false,
        })
    }

    pub(crate) fn page(total: usize, items: &[serde_json::Value]) -> SearchPage {
        serde_json::from_value(serde_json::json!({
            "total_count": total, "incomplete_results": false, "items": items,
        }))
        .unwrap()
    }

    #[test]
    fn a_repository_needs_the_topic_of_a_game() {
        let found = find(&[(TOPIC, 1)], &|_, _| {
            Ok(page(
                4,
                &[
                    repository("Sora/Camera", &["kh1", TOPIC]),
                    repository("Riku/Any-Game", &[TOPIC]),
                    repository("Aqua/Both", &["bbs", "kh2", OTHER_TOPIC, TOPIC]),
                    repository("bad name/../x", &["kh2", TOPIC]),
                ],
            ))
        })
        .unwrap();
        assert!(found.complete);
        let repositories = found
            .repositories
            .iter()
            .map(|item| (item.repository.as_str(), item.games.clone()))
            .collect::<Vec<_>>();
        assert_eq!(
            repositories,
            [
                (
                    "Aqua/Both",
                    BTreeSet::from(["kh2-final-mix", "kh-birth-by-sleep-final-mix"])
                ),
                ("Sora/Camera", BTreeSet::from(["kh1-final-mix"])),
            ]
        );
    }

    #[test]
    fn every_page_is_read_within_the_searches_github_allows() {
        let searches = Mutex::new(Vec::new());
        let find_total = |total: usize| {
            searches.lock().unwrap().clear();
            find(&[(TOPIC, 1)], &|topic, number| {
                assert_eq!(topic, TOPIC);
                searches.lock().unwrap().push(number);
                Ok(page(
                    total,
                    &[repository(&format!("Sora/Mod-{number}"), &["kh2"])],
                ))
            })
            .unwrap()
        };
        assert!(find_total(0).complete);
        assert_eq!(*searches.lock().unwrap(), [1]);

        let found = find_total(378);
        assert!(found.complete);
        assert_eq!(found.repositories.len(), 4);
        let mut asked = searches.lock().unwrap().clone();
        asked.sort();
        assert_eq!(asked, [1, 2, 3, 4]);

        assert!(!find_total(5_000).complete);
        assert_eq!(searches.lock().unwrap().len(), MAX_SEARCHES);
    }

    #[test]
    fn several_topics_share_the_searches_and_list_each_repository_once() {
        let searches = Mutex::new(Vec::new());
        let find_total = |total: usize| {
            searches.lock().unwrap().clear();
            find(&[(TOPIC, 1), (OTHER_TOPIC, 4)], &|topic, number| {
                searches.lock().unwrap().push((topic.to_owned(), number));
                Ok(if topic == TOPIC {
                    page(1, &[repository("Sora/Mod-1", &["kh2", TOPIC])])
                } else {
                    page(
                        total,
                        &[repository(&format!("Sora/Mod-{number}"), &["kh2", topic])],
                    )
                })
            })
            .unwrap()
        };
        let found = find_total(378);
        assert!(found.complete);
        assert_eq!(found.repositories.len(), 4);
        assert_eq!(searches.lock().unwrap().len(), 5);

        assert_eq!(find_total(612).repositories.len(), 7);
        assert_eq!(searches.lock().unwrap().len(), 8);

        assert!(!find_total(5_000).complete);
        assert_eq!(searches.lock().unwrap().len(), MAX_SEARCHES);
    }

    #[test]
    fn a_failed_search_is_reported_instead_of_showing_a_partial_list() {
        let error = find(&[(TOPIC, 1)], &|_, number| match number {
            1 => Ok(page(200, &[])),
            _ => Err("GitHub search limit reached".into()),
        })
        .unwrap_err();
        assert_eq!(error, "GitHub search limit reached");
    }
}
