//! The mods of the catalog.

use moogle_product_catalog::{CODED_PORT, DAYS_PORT};
use serde::Serialize;

use super::Result;
use crate::github::search::{Found, Listed};

/// The mods of these games are only folders, without a `mod.yml`. The ones of Melody of Memory
/// can be too, but most of them only have an installer.
const FOLDER_GAMES: [&str; 2] = [DAYS_PORT, CODED_PORT];
const MOD_TOPIC: &str = "moogle-workshop";

/// The topics to look for and how many pages to ask for at once.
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
    #[serde(flatten)]
    listed: Listed,
    /// Imported packages use this identifier followed by a dot and the game.
    package_id: String,
    /// None of its games accepts mods from this application.
    link_only: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Catalog {
    mods: Vec<CatalogMod>,
    complete: bool,
}

impl Catalog {
    pub(super) fn new(found: Found) -> Result<Self> {
        let mods = found.repositories.into_iter().map(catalog_mod);
        Ok(Self {
            mods: mods.collect::<Result<_>>()?,
            complete: found.complete,
        })
    }

    /// Whether a mod can only be added when it has a `mod.yml`.
    pub(super) fn needs_recipe(&self, repository: &str) -> bool {
        let mut mods = self.mods.iter().map(|item| &item.listed);
        !mods.any(|item| {
            item.repository.eq_ignore_ascii_case(repository)
                && FOLDER_GAMES.iter().any(|game| item.games.contains(game))
        })
    }
}

fn catalog_mod(listed: Listed) -> Result<CatalogMod> {
    let url = reqwest::Url::parse(&format!("https://github.com/{}", listed.repository))
        .map_err(|error| error.to_string())?;
    Ok(CatalogMod {
        package_id: moogle_repository_import::package_id_prefix(&url),
        link_only: !listed.accepts_mods,
        listed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::search::find;
    use crate::github::search::tests::{page, repository};

    fn catalog(items: &[serde_json::Value]) -> Catalog {
        let found = find(&[(MOD_TOPIC, 1)], &|_, _| Ok(page(items.len(), items)));
        Catalog::new(found.unwrap()).unwrap()
    }

    #[test]
    fn the_interface_receives_what_each_card_shows() {
        let catalog = catalog(&[
            repository("Sora/Camera", &["kh1", MOD_TOPIC]),
            repository("Sora/Cards", &["khml", MOD_TOPIC]),
        ]);
        assert_eq!(
            serde_json::to_value(&catalog.mods[0]).unwrap(),
            serde_json::json!({
                "repository": "Sora/Camera", "description": "Text", "games": ["kh1-final-mix"],
                "stars": 3, "updatedAt": "2026-12-27T23:53:15Z",
                "packageId": "external.github.com.sora.camera", "linkOnly": false,
            })
        );
        assert!(catalog.mods[1].link_only);
    }

    #[test]
    fn the_mods_that_are_only_folders_do_not_need_a_recipe() {
        let catalog = catalog(&[
            repository("Sora/Days", &["khdays", MOD_TOPIC]),
            repository("Sora/Songs", &["khmom", MOD_TOPIC]),
        ]);
        assert!(!catalog.needs_recipe("sora/days"));
        assert!(catalog.needs_recipe("Sora/Songs"));
        assert!(catalog.needs_recipe("Sora/Other"));
    }

    #[test]
    fn a_published_version_lists_only_its_own_topic() {
        assert_eq!(listed_topics(), [(MOD_TOPIC, 1)]);
    }
}
