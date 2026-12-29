use std::collections::BTreeSet;
use std::sync::Mutex;

use super::github::{SearchPage, checked_repository};
use super::listing::{
    Catalog, LISTED, MAX_SEARCHES, MOD_TOPIC, OTHER_MODS_TOPIC, catalog_mod, load,
};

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
                repository("Aqua/Both", &["bbs", "kh2", OTHER_MODS_TOPIC, MOD_TOPIC]),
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
        (&["khdays"], "kh-358-2-days-port", false),
        (&["kh-coded"], "kh-coded", false),
        (&["kh-recoded"], "kh-recoded", true),
    ] {
        let repository = serde_json::from_value(repository("Sora/Mod", topics)).unwrap();
        let found = catalog_mod(repository).unwrap();
        assert_eq!(found.games, BTreeSet::from([game]));
        assert_eq!(found.link_only, link_only, "{topics:?}");
    }
    let days = serde_json::from_value(repository("Sora/Days", &["khdays"])).unwrap();
    let catalog = Catalog {
        mods: vec![catalog_mod(days).unwrap()],
        complete: true,
    };
    assert!(!catalog.needs_recipe("sora/days"));
    assert!(catalog.needs_recipe("Sora/Other"));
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
fn only_the_wide_catalog_lists_other_mods() {
    let is_wide = LISTED.iter().any(|(topic, _)| *topic == OTHER_MODS_TOPIC);
    assert_eq!(is_wide, cfg!(feature = "wide-catalog"));
}

#[test]
fn several_topics_share_the_searches_and_list_each_mod_once() {
    let searches = Mutex::new(Vec::new());
    let load_total = |total: usize| {
        searches.lock().unwrap().clear();
        load(
            &[(MOD_TOPIC, 1), (OTHER_MODS_TOPIC, 4)],
            &|topic, number| {
                searches.lock().unwrap().push((topic.to_owned(), number));
                Ok(if topic == MOD_TOPIC {
                    page(1, &[repository("Sora/Mod-1", &["kh2", MOD_TOPIC])])
                } else {
                    page(
                        total,
                        &[repository(&format!("Sora/Mod-{number}"), &["kh2", topic])],
                    )
                })
            },
        )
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
