//! A mod for the tests.

use moogle_domain::{EditionId, GameId, ModId};
use moogle_library::{PackageKey, PackageRecord, PackageVariant};
use semver::Version;
use std::path::PathBuf;

pub(crate) fn record(name: &str) -> PackageRecord {
    PackageRecord {
        key: PackageKey {
            mod_id: ModId::new(name).unwrap(),
            version: Version::new(1, 0, 0),
        },
        path: if cfg!(windows) {
            PathBuf::from(format!(r"C:\mods\{name}.khmod"))
        } else {
            PathBuf::from(format!("/mods/{name}.khmod"))
        },
        name: name.into(),
        authors: vec!["Fixture Author".into()],
        dependencies: vec![],
        conflicts: vec![],
        variants: vec![PackageVariant {
            id: "default".into(),
            games: vec![GameId::new("kh1-final-mix").unwrap()],
            editions: vec![EditionId::new("pc-hd-1.5-2.5").unwrap()],
            operation_count: 1,
            options: Vec::new(),
        }],
    }
}
