use super::*;
use moogle_domain::{EditionId, GameId, ModId, ProfileId};
use moogle_library::{
    ModLibrary, PackageConflict, PackageDependency, PackageKey, PackageRecord, PackageVariant,
};
use semver::{Version, VersionReq};
use std::path::PathBuf;

fn path(id: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(format!(r"C:\mods\{id}.khmod"))
    } else {
        PathBuf::from(format!("/mods/{id}.khmod"))
    }
}

fn record(id: &str, version: &str) -> PackageRecord {
    let mod_id = ModId::new(id).expect("valid mod id");
    PackageRecord {
        key: PackageKey {
            mod_id,
            version: Version::parse(version).expect("valid version"),
        },
        path: path(id),
        name: id.to_owned(),
        authors: vec!["Tester".to_owned()],
        dependencies: Vec::new(),
        conflicts: Vec::new(),
        variants: vec![PackageVariant {
            id: "default".to_owned(),
            games: vec![GameId::new("kh.test").expect("valid game")],
            editions: Vec::new(),
            operation_count: 1,
            options: Vec::new(),
        }],
    }
}

fn dependency(id: &str, requirement: &str, optional: bool) -> PackageDependency {
    PackageDependency {
        mod_id: ModId::new(id).expect("valid dependency id"),
        requirement: VersionReq::parse(requirement).expect("valid requirement"),
        optional,
        url: None,
    }
}

fn library_with(records: Vec<PackageRecord>) -> (ModLibrary, ProfileId) {
    let mut library = ModLibrary::default();
    let keys = records
        .iter()
        .map(|record| record.key.clone())
        .collect::<Vec<_>>();
    for record in records {
        library.import_package(record).expect("valid package");
    }
    let profile = library
        .create_profile(
            "Resolver",
            EditionId::new("pc.test").expect("valid edition"),
        )
        .expect("valid profile");
    for (priority, key) in keys.into_iter().enumerate() {
        library
            .assign_mod(profile, key.clone(), "default", priority as i32)
            .expect("assign package");
        library
            .set_mod_enabled(profile, &key.mod_id, true)
            .expect("enable package");
    }
    (library, profile)
}

#[test]
fn dependencies_are_ordered_before_dependants() {
    let dependency_record = record("core.mod", "1.0.0");
    let mut dependant = record("feature.mod", "1.0.0");
    dependant
        .dependencies
        .push(dependency("core.mod", "^1", false));
    let (mut library, profile) = library_with(vec![dependant, dependency_record]);
    library
        .set_mod_priority(profile, &ModId::new("core.mod").expect("valid id"), 100)
        .expect("change priority");

    let report = ProfileResolver::resolve(&library, profile).expect("resolve");
    assert!(report.can_plan());
    assert_eq!(report.ordered[0].package.mod_id.as_str(), "core.mod");
    assert_eq!(report.ordered[1].package.mod_id.as_str(), "feature.mod");
    assert_eq!(report.ordered[0].priority, 0);
    assert_eq!(report.ordered[1].priority, 1);
}

#[test]
fn top_rank_applies_last_and_moving_to_top_changes_precedence() {
    let (mut library, profile) = library_with(vec![
        record("top.mod", "1.0.0"),
        record("bottom.mod", "1.0.0"),
    ]);
    let report = ProfileResolver::resolve(&library, profile).unwrap();
    assert_eq!(
        report
            .ordered
            .iter()
            .map(|item| item.package.mod_id.as_str())
            .collect::<Vec<_>>(),
        ["bottom.mod", "top.mod"]
    );
    library
        .move_mod(
            profile,
            &ModId::new("bottom.mod").unwrap(),
            moogle_library::MoveDirection::First,
            &[],
        )
        .unwrap();
    let report = ProfileResolver::resolve(&library, profile).unwrap();
    assert_eq!(
        report
            .ordered
            .iter()
            .map(|item| item.package.mod_id.as_str())
            .collect::<Vec<_>>(),
        ["top.mod", "bottom.mod"]
    );
}

#[test]
fn missing_disabled_and_optional_dependencies_are_distinguished() {
    let disabled = record("disabled.mod", "1.0.0");
    let mut source = record("source.mod", "1.0.0");
    source.dependencies = vec![
        dependency("missing.mod", "*", false),
        dependency("disabled.mod", "*", false),
        dependency("optional.mod", "*", true),
    ];
    let (mut library, profile) = library_with(vec![source, disabled]);
    library
        .set_mod_enabled(
            profile,
            &ModId::new("disabled.mod").expect("valid id"),
            false,
        )
        .expect("disable dependency");

    let report = ProfileResolver::resolve(&library, profile).expect("resolve");
    assert_eq!(report.issues.len(), 2);
    assert!(matches!(
        report.issues[0],
        ResolutionIssue::MissingDependency { .. }
    ));
    assert!(matches!(
        report.issues[1],
        ResolutionIssue::DisabledDependency { .. }
    ));
}

#[test]
fn incompatible_dependency_versions_block_planning() {
    let dependency_record = record("core.mod", "1.5.0");
    let mut source = record("source.mod", "1.0.0");
    source
        .dependencies
        .push(dependency("core.mod", ">=2", false));
    let (library, profile) = library_with(vec![source, dependency_record]);

    let report = ProfileResolver::resolve(&library, profile).expect("resolve");
    assert!(!report.can_plan());
    assert!(matches!(
        report.issues.as_slice(),
        [ResolutionIssue::IncompatibleDependencyVersion { .. }]
    ));
}

#[test]
fn declared_conflicts_are_reported_once() {
    let mut first = record("a.mod", "1.0.0");
    let mut second = record("b.mod", "1.0.0");
    first.conflicts.push(PackageConflict {
        mod_id: second.key.mod_id.clone(),
        requirement: VersionReq::STAR,
    });
    second.conflicts.push(PackageConflict {
        mod_id: first.key.mod_id.clone(),
        requirement: VersionReq::STAR,
    });
    let (library, profile) = library_with(vec![second, first]);

    let report = ProfileResolver::resolve(&library, profile).expect("resolve");
    assert_eq!(report.issues.len(), 1);
    assert_eq!(
        report.issues[0],
        ResolutionIssue::DeclaredConflict {
            first: ModId::new("a.mod").expect("valid id"),
            second: ModId::new("b.mod").expect("valid id"),
        }
    );
}

#[test]
fn dependency_cycles_are_deterministic_and_blocking() {
    let mut first = record("a.mod", "1.0.0");
    let mut second = record("b.mod", "1.0.0");
    first.dependencies.push(dependency("b.mod", "*", false));
    second.dependencies.push(dependency("a.mod", "*", false));
    let (library, profile) = library_with(vec![second, first]);

    let report = ProfileResolver::resolve(&library, profile).expect("resolve");
    assert!(!report.can_plan());
    assert!(matches!(
        &report.issues[0],
        ResolutionIssue::DependencyCycle { mods }
            if mods.iter().map(ModId::as_str).collect::<Vec<_>>() == ["a.mod", "b.mod"]
    ));
    assert_eq!(
        report
            .ordered
            .iter()
            .map(|selection| selection.package.mod_id.as_str())
            .collect::<Vec<_>>(),
        ["a.mod", "b.mod"]
    );
}
