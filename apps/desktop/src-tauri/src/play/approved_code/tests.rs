use super::commands::{ApprovedMods, approved_names};
use super::review::{ExternalCode, Review, ReviewedMod};
use super::store::{Approval, ApprovedCode, Kind, MAX_BYTES};

fn code(game: &str, name: &str, digest: &str, origin: Option<&str>) -> ExternalCode {
    ExternalCode {
        approval: Approval {
            kind: if origin.is_some() {
                Kind::Script
            } else {
                Kind::Runtime
            },
            game: game.into(),
            name: name.into(),
            digest: digest.into(),
        },
        origin: origin.map(|name| (format!("id.{name}"), name.to_owned())),
        file: name.into(),
    }
}

fn names(store: &ApprovedCode) -> ApprovedMods {
    approved_names(store.load())
}

#[test]
fn approvals_add_up_by_mod_and_can_be_forgotten() {
    let folder = tempfile::tempdir().unwrap();
    let store = ApprovedCode::new(folder.path().join("new/approved-code.json"));
    assert!(store.load().is_empty());
    store.forget().unwrap();
    store
        .remember(&[code("kh1", "LuaBackend", "9", None)])
        .unwrap();
    assert_eq!(
        names(&store),
        ApprovedMods {
            mods: vec![],
            loader_only: true
        }
    );
    store
        .remember(&[
            code("kh1", "a.lua", "1", Some("zeta")),
            code("kh1", "b.lua", "2", Some("zeta")),
            code("kh1", "c.lua", "3", Some("Alpha")),
        ])
        .unwrap();
    // The same file from another mod keeps both names.
    store
        .remember(&[code("kh1", "c.lua", "3", Some("beta"))])
        .unwrap();
    assert_eq!(
        names(&store),
        ApprovedMods {
            mods: vec!["Alpha".into(), "beta".into(), "zeta".into()],
            loader_only: false
        }
    );
    // These are the names that ApprovedCode.tsx reads.
    assert_eq!(
        serde_json::to_value(names(&store)).unwrap(),
        serde_json::json!({ "mods": ["Alpha", "beta", "zeta"], "loaderOnly": false })
    );
    store.forget().unwrap();
    assert_eq!(
        names(&store),
        ApprovedMods {
            mods: vec![],
            loader_only: false
        }
    );
}

#[test]
fn a_review_names_the_mods_and_marks_only_what_changed() {
    let folder = tempfile::tempdir().unwrap();
    let store = ApprovedCode::new(folder.path().join("approved-code.json"));
    let first = [
        code("kh1", "a.lua", "1", Some("one")),
        code("kh1", "b.lua", "2", Some("one")),
        code("kh1", "loader", "9", None),
    ];
    let review = Review::new(&first, Some(&store));
    assert!(!review.approved && !review.loader_changed);
    assert_eq!(
        review.mods,
        [ReviewedMod {
            name: "one".into(),
            changed: false,
            files: vec!["a.lua".into(), "b.lua".into()]
        }]
    );
    store.remember(&first).unwrap();
    assert!(Review::new(&first, Some(&store)).approved);
    // Without the memory nothing is approved, and neither is an empty list.
    assert!(!Review::new(&first, None).approved);
    assert!(!Review::new(&[], Some(&store)).approved);

    // Another game, name or version is not the approved file.
    for other in [
        code("kh2", "a.lua", "1", Some("one")),
        code("kh1", "c.lua", "1", Some("one")),
        code("kh1", "a.lua", "3", Some("one")),
    ] {
        assert!(!Review::new(&[other], Some(&store)).approved);
    }
    let review = Review::new(
        &[
            code("kh1", "a.lua", "1", Some("one")),
            code("kh1", "z.lua", "5", Some("two")),
            code("kh1", "loader", "10", None),
        ],
        Some(&store),
    );
    assert!(!review.approved && review.loader_changed);
    let changed = review
        .mods
        .iter()
        .map(|item| (item.name.as_str(), item.changed))
        .collect::<Vec<_>>();
    assert_eq!(changed, [("one", false), ("two", true)]);
}

#[test]
fn a_file_that_cannot_be_trusted_approves_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("approved-code.json");
    let store = ApprovedCode::new(path.clone());
    let items = [code("kh1", "a.lua", "1", Some("one"))];
    store.remember(&items).unwrap();
    let valid = std::fs::read_to_string(&path).unwrap();
    for text in [
        String::new(),
        valid[..valid.len() / 2].to_owned(),
        valid.replace("\"schemaVersion\": 1", "\"schemaVersion\": 2"),
        valid.replace("\"script\"", "\"anything\""),
        format!("{valid}{}", " ".repeat(MAX_BYTES as usize)),
    ] {
        assert_ne!(text, valid);
        std::fs::write(&path, text).unwrap();
        assert!(store.load().is_empty());
    }
    // The next approval repairs it.
    store.remember(&items).unwrap();
    assert!(Review::new(&items, Some(&store)).approved);
}
