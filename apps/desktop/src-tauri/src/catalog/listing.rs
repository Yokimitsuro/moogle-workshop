//! Makes the list of mods from the topics of their repositories.

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

use super::Result;
use super::github::{PAGE_SIZE, Repository, SearchPage, checked_repository};

/// Games whose mods cannot be added here yet. They are listed with a link to
/// their page.
const LINK_ONLY_TOPICS: [(&str, &str); 3] = [
    ("khmom", "kh-melody-of-memory"),
    ("khrecoded", "kh-recoded"),
    ("kh-recoded", "kh-recoded"),
];
/// The mods of these games are only folders, without a `mod.yml`.
const FOLDER_GAMES: [&str; 2] = ["kh-358-2-days-port", "kh-coded"];
pub(super) const MOD_TOPIC: &str = "moogle-workshop";
/// Without an account GitHub answers ten searches a minute. Asking for every mod
/// and sorting them here takes fewer searches than asking for each game.
pub(super) const MAX_SEARCHES: usize = 10;

/// The topics to look for and how many pages to ask for at once.
/// GitHub is slow, so the pages are not requested one after another.
///
/// Who builds the application can add one more topic. Published versions have none.
pub(super) fn listed_topics() -> Vec<(&'static str, usize)> {
    let mut topics = vec![(MOD_TOPIC, 1)];
    topics.extend(option_env!("MOOGLE_WORKSHOP_EXTRA_TOPIC").map(|topic| (topic, 4)));
    topics
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMod {
    /// `Owner/Name` on GitHub.
    pub(super) repository: String,
    description: Option<String>,
    pub(super) games: BTreeSet<&'static str>,
    stars: u64,
    updated_at: Option<String>,
    /// Imported packages use this identifier followed by a dot and the game.
    package_id: String,
    /// None of its games accepts mods from this application.
    pub(super) link_only: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Catalog {
    pub(super) mods: Vec<CatalogMod>,
    /// False when GitHub has more mods than one load may ask for.
    pub(super) complete: bool,
}

impl Catalog {
    /// Whether a mod can only be added when it has a `mod.yml`.
    pub(super) fn needs_recipe(&self, repository: &str) -> bool {
        let mut mods = self.mods.iter();
        !mods.any(|item| {
            item.repository.eq_ignore_ascii_case(repository)
                && FOLDER_GAMES.iter().any(|game| item.games.contains(game))
        })
    }
}

pub(super) fn load(
    topics: &[(&'static str, usize)],
    search: &(dyn Fn(&str, usize) -> Result<SearchPage> + Sync),
) -> Result<Catalog> {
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
    // A mod can carry several topics, and one can move between pages meanwhile.
    let mods = pages
        .into_iter()
        .flat_map(|page| page.items)
        .filter_map(catalog_mod)
        .map(|item| (item.repository.to_lowercase(), item))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect();
    Ok(Catalog { mods, complete })
}

fn fetch(
    searches: &[(&'static str, usize)],
    search: &(dyn Fn(&str, usize) -> Result<SearchPage> + Sync),
) -> Result<Vec<SearchPage>> {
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

pub(super) fn catalog_mod(repository: Repository) -> Option<CatalogMod> {
    let mut games = repository
        .topics
        .iter()
        .filter_map(|topic| moogle_repository_import::known_game(topic))
        .collect::<BTreeSet<_>>();
    let link_only = games.is_empty();
    games.extend(
        LINK_ONLY_TOPICS
            .iter()
            .filter(|(topic, _)| repository.topics.iter().any(|own| own == topic))
            .map(|(_, game)| *game),
    );
    if games.is_empty() || checked_repository(&repository.full_name).is_err() {
        return None;
    }
    let url = reqwest::Url::parse(&format!("https://github.com/{}", repository.full_name)).ok()?;
    Some(CatalogMod {
        package_id: moogle_repository_import::package_id_prefix(&url),
        repository: repository.full_name,
        description: repository
            .description
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty()),
        games,
        stars: repository.stargazers_count,
        updated_at: repository.pushed_at,
        link_only,
    })
}
