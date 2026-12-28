//! Mods that their authors published on GitHub for this application: they carry
//! the topics `moogle-workshop` and the game, which is any name that a `mod.yml`
//! may use. Only public listings are read here; adding a mod goes
//! through the same review as any other link.
use base64::{Engine, engine::general_purpose::STANDARD};
use moogle_mod_package::{MAX_ICON_BYTES, image_mime};
use reqwest::StatusCode;
use reqwest::blocking::{Client, Response};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

/// Games whose mods cannot be added here yet. They are listed with a link to
/// their page.
const LINK_ONLY_TOPICS: [(&str, &str); 5] = [
    ("khmom", "kh-melody-of-memory"),
    ("khdays", "kh-358-2-days"),
    ("kh-days", "kh-358-2-days"),
    ("khrecoded", "kh-recoded"),
    ("kh-recoded", "kh-recoded"),
];
const MOD_TOPIC: &str = "moogle-workshop";
/// The mod topics to look for, each with the pages asked for at once. GitHub
/// needs seconds for each search, so waiting for the first page of a long list to
/// know how many follow would double the time.
const LISTED: &[(&str, usize)] = if cfg!(feature = "openkh-catalog") {
    &[(MOD_TOPIC, 1), ("openkh-mod", 4)]
} else {
    &[(MOD_TOPIC, 1)]
};
const PAGE_SIZE: usize = 100;
/// Without an account GitHub answers ten searches a minute. Asking for every mod
/// and sorting them here takes fewer searches than asking for each game.
const MAX_SEARCHES: usize = 10;
const MAX_LISTING_BYTES: u64 = 8 * 1024 * 1024;
const FRESH: Duration = Duration::from_secs(15 * 60);

type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMod {
    /// `Owner/Name` on GitHub.
    repository: String,
    description: Option<String>,
    games: BTreeSet<&'static str>,
    stars: u64,
    updated_at: Option<String>,
    /// Imported packages use this identifier followed by a dot and the game.
    package_id: String,
    /// None of its games accepts mods from this application.
    link_only: bool,
}

#[derive(Debug, Serialize)]
pub struct CatalogDetails {
    icon: Option<String>,
    /// Only a repository with `mod.yml` can be added. Others, such as mods with
    /// their own installer, are used from their page.
    importable: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Catalog {
    mods: Vec<CatalogMod>,
    /// False when GitHub has more mods than one load may ask for.
    complete: bool,
}

#[derive(Default)]
pub struct Listing(Mutex<Option<(Instant, Catalog)>>);

#[derive(Deserialize)]
struct SearchPage {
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

/// The mods of every supported game. They are kept for some minutes, so opening
/// the catalog again is immediate and does not use up GitHub's searches.
#[tauri::command]
pub async fn mod_catalog(app: tauri::AppHandle, refresh: bool) -> Result<Catalog> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Listing>();
        let mut listing = state.0.lock().map_err(|error| error.to_string())?;
        if let Some((loaded, catalog)) = listing.as_ref()
            && !refresh
            && loaded.elapsed() < FRESH
        {
            return Ok(catalog.clone());
        }
        let catalog = load(LISTED, &search)?;
        *listing = Some((Instant::now(), catalog.clone()));
        Ok(catalog)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Read when the card of a mod comes into view.
#[tauri::command]
pub async fn mod_catalog_details(repository: String) -> Result<CatalogDetails> {
    tauri::async_runtime::spawn_blocking(move || {
        let repository = checked_repository(&repository)?;
        let file = |name| format!("https://raw.githubusercontent.com/{repository}/HEAD/{name}");
        std::thread::scope(|scope| {
            let icon = scope.spawn(|| icon(&file("icon.png")));
            let manifest = client()?
                .head(file("mod.yml"))
                .send()
                .map_err(|error| format!("GitHub could not be reached: {error}"))?;
            Ok(CatalogDetails {
                // A missing or unreadable picture is normal.
                icon: icon.join().ok().and_then(Result::ok).flatten(),
                // Any other answer proves nothing; the import explains its problem.
                importable: manifest.status() != StatusCode::NOT_FOUND,
            })
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

/// OpenKH mods keep their picture in `icon.png`.
fn icon(url: &str) -> Result<Option<String>> {
    let bytes = body(get(url)?, MAX_ICON_BYTES)?;
    Ok(image_mime(&bytes, 8_000_000)
        .map(|mime| format!("data:{mime};base64,{}", STANDARD.encode(bytes))))
}

#[tauri::command]
pub async fn open_catalog_mod(app: tauri::AppHandle, repository: String) -> Result<()> {
    // The page is always GitHub's; the interface never passes an address.
    let url = format!("https://github.com/{}", checked_repository(&repository)?);
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| error.to_string())
}

fn load(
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

fn catalog_mod(repository: Repository) -> Option<CatalogMod> {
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

fn checked_repository(name: &str) -> Result<&str> {
    let valid = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && part.bytes().any(|byte| byte != b'.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    name.split_once('/')
        .filter(|(owner, repository)| valid(owner) && valid(repository))
        .map(|_| name)
        .ok_or_else(|| "Invalid GitHub repository name".to_owned())
}

fn search(topic: &str, page: usize) -> Result<SearchPage> {
    let response = get(&format!(
        "https://api.github.com/search/repositories?q=topic:{topic}&sort=stars&order=desc&per_page={PAGE_SIZE}&page={page}"
    ))?;
    let bytes = body(response, MAX_LISTING_BYTES)?;
    serde_json::from_slice(&bytes).map_err(|error| format!("Unexpected GitHub answer: {error}"))
}

fn client() -> Result<&'static Client> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    Ok(match CLIENT.get() {
        Some(client) => client,
        None => {
            let client = Client::builder()
                .user_agent("MoogleWorkshop/0.1")
                .https_only(true)
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(30))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|error| error.to_string())?;
            CLIENT.get_or_init(|| client)
        }
    })
}

fn get(url: &str) -> Result<Response> {
    client()?
        .get(url)
        .send()
        .map_err(|error| format!("GitHub could not be reached: {error}"))
}

fn body(response: Response, limit: u64) -> Result<Vec<u8>> {
    match response.status() {
        StatusCode::OK => {}
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            return Err("GitHub search limit reached".into());
        }
        status => return Err(format!("GitHub answered with an error: {status}")),
    }
    let mut bytes = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("GitHub could not be reached: {error}"))?;
    if bytes.len() as u64 > limit {
        return Err("The file from GitHub is too large".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository(name: &str, topics: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "full_name": name, "description": "  Text  ", "topics": topics,
            "stargazers_count": 3, "pushed_at": "2026-12-27T23:53:15Z", "private": false,
        })
    }

    fn page(total: usize, items: &[serde_json::Value]) -> SearchPage {
        serde_json::from_value(serde_json::json!({
            "total_count": total, "incomplete_results": false, "items": items,
        }))
        .unwrap()
    }

    #[test]
    fn a_mod_needs_the_topic_of_a_supported_game() {
        let catalog = load(&[(MOD_TOPIC, 1)], &|_, _| {
            Ok(page(
                4,
                &[
                    repository("Sora/Camera", &["kh1", MOD_TOPIC]),
                    repository("Riku/Any-Game", &[MOD_TOPIC]),
                    repository("Aqua/Both", &["bbs", "kh2", "openkh-mod", MOD_TOPIC]),
                    repository("bad name/../x", &["kh2", MOD_TOPIC]),
                ],
            ))
        })
        .unwrap();
        assert!(catalog.complete);
        let found = catalog
            .mods
            .iter()
            .map(|item| (item.repository.as_str(), item.games.clone()))
            .collect::<Vec<_>>();
        assert_eq!(
            found,
            [
                (
                    "Aqua/Both",
                    BTreeSet::from(["kh2-final-mix", "kh-birth-by-sleep-final-mix"])
                ),
                ("Sora/Camera", BTreeSet::from(["kh1-final-mix"])),
            ]
        );
        assert_eq!(
            serde_json::to_value(&catalog.mods[1]).unwrap(),
            serde_json::json!({
                "repository": "Sora/Camera", "description": "Text", "games": ["kh1-final-mix"],
                "stars": 3, "updatedAt": "2026-12-27T23:53:15Z",
                "packageId": "external.github.com.sora.camera", "linkOnly": false,
            })
        );
    }

    #[test]
    fn a_game_can_have_several_topics() {
        for (topics, game, link_only) in [
            (&["ddd", "kh3d"][..], "kh-dream-drop-distance-hd", false),
            (&["ddd"], "kh-dream-drop-distance-hd", false),
            (&["com"], "kh-re-chain-of-memories", false),
            (&["recom"], "kh-re-chain-of-memories", false),
            (&["kh02"], "kh-0.2-birth-by-sleep", false),
            (&["kh3"], "kh3-remind", false),
            (&["khmom"], "kh-melody-of-memory", true),
            (&["khdays"], "kh-358-2-days", true),
            (&["kh-recoded"], "kh-recoded", true),
        ] {
            let repository = serde_json::from_value(repository("Sora/Mod", topics)).unwrap();
            let found = catalog_mod(repository).unwrap();
            assert_eq!(found.games, BTreeSet::from([game]));
            assert_eq!(found.link_only, link_only, "{topics:?}");
        }
        let both = serde_json::from_value(repository("Sora/Mod", &["kh2", "khmom"])).unwrap();
        assert!(!catalog_mod(both).unwrap().link_only);
    }

    #[test]
    fn every_page_is_read_within_the_searches_github_allows() {
        let searches = Mutex::new(Vec::new());
        let load_total = |total: usize| {
            searches.lock().unwrap().clear();
            load(&[(MOD_TOPIC, 1)], &|topic, number| {
                assert_eq!(topic, MOD_TOPIC);
                searches.lock().unwrap().push(number);
                Ok(page(
                    total,
                    &[repository(&format!("Sora/Mod-{number}"), &["kh2"])],
                ))
            })
            .unwrap()
        };
        assert!(load_total(0).complete);
        assert_eq!(*searches.lock().unwrap(), [1]);

        let catalog = load_total(378);
        assert!(catalog.complete);
        assert_eq!(catalog.mods.len(), 4);
        let mut asked = searches.lock().unwrap().clone();
        asked.sort();
        assert_eq!(asked, [1, 2, 3, 4]);

        assert!(!load_total(5_000).complete);
        assert_eq!(searches.lock().unwrap().len(), MAX_SEARCHES);
    }

    #[test]
    fn only_personal_builds_list_the_mods_published_for_openkh() {
        let openkh = LISTED.iter().any(|(topic, _)| *topic == "openkh-mod");
        assert_eq!(openkh, cfg!(feature = "openkh-catalog"));
    }

    #[test]
    fn several_topics_share_the_searches_and_list_each_mod_once() {
        let searches = Mutex::new(Vec::new());
        let load_total = |total: usize| {
            searches.lock().unwrap().clear();
            load(&[(MOD_TOPIC, 1), ("openkh-mod", 4)], &|topic, number| {
                searches.lock().unwrap().push((topic.to_owned(), number));
                Ok(if topic == MOD_TOPIC {
                    page(1, &[repository("Sora/Mod-1", &["kh2", MOD_TOPIC])])
                } else {
                    page(
                        total,
                        &[repository(&format!("Sora/Mod-{number}"), &["kh2", topic])],
                    )
                })
            })
            .unwrap()
        };
        let catalog = load_total(378);
        assert!(catalog.complete);
        assert_eq!(catalog.mods.len(), 4);
        assert_eq!(searches.lock().unwrap().len(), 5);

        assert_eq!(load_total(612).mods.len(), 7);
        assert_eq!(searches.lock().unwrap().len(), 8);

        assert!(!load_total(5_000).complete);
        assert_eq!(searches.lock().unwrap().len(), MAX_SEARCHES);
    }

    #[test]
    fn a_failed_search_is_reported_instead_of_showing_a_partial_list() {
        let error = load(&[(MOD_TOPIC, 1)], &|_, number| match number {
            1 => Ok(page(200, &[])),
            _ => Err("GitHub search limit reached".into()),
        })
        .unwrap_err();
        assert_eq!(error, "GitHub search limit reached");
    }

    #[test]
    fn only_plain_repository_names_become_addresses() {
        assert!(checked_repository("Zurphing/LUA_Multiple.Menus-2").is_ok());
        for name in [
            "Sora", "Sora/", "/Mod", "Sora/..", "../Mod", "a/b/c", "a/b?c", "a/b#c", "a/b c",
        ] {
            assert!(checked_repository(name).is_err(), "{name}");
        }
    }
}
