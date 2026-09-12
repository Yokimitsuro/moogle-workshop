//! Deterministic dependency and conflict resolution for local mod profiles.

use moogle_domain::{ModId, ProfileId};
use moogle_library::{LibraryError, ModLibrary, PackageKey, PackageRecord, ProfileMod};
use semver::{Version, VersionReq};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

/// One enabled package selection ready for game-independent planning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSelection {
    /// Selected immutable package release.
    pub package: PackageKey,
    /// Selected package-local variant.
    pub variant_id: String,
    /// Deterministic precedence after dependency ordering.
    pub priority: i32,
    /// Optional operation groups enabled for this profile selection.
    pub enabled_options: BTreeSet<String>,
}

/// A blocking issue found while resolving an enabled profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ResolutionIssue {
    /// A required dependency is not assigned to the profile.
    MissingDependency {
        /// Mod declaring the requirement.
        source: ModId,
        /// Required mod identity.
        dependency: ModId,
        /// Accepted versions.
        requirement: VersionReq,
    },
    /// A required dependency is assigned but disabled.
    DisabledDependency {
        /// Mod declaring the requirement.
        source: ModId,
        /// Disabled mod identity.
        dependency: ModId,
    },
    /// An enabled dependency has an incompatible version.
    IncompatibleDependencyVersion {
        /// Mod declaring the requirement.
        source: ModId,
        /// Dependency with the incompatible release.
        dependency: ModId,
        /// Enabled release version.
        actual: Version,
        /// Accepted versions.
        requirement: VersionReq,
    },
    /// Two enabled releases match a declared incompatibility.
    DeclaredConflict {
        /// First mod in stable lexical order.
        first: ModId,
        /// Second mod in stable lexical order.
        second: ModId,
    },
    /// Enabled dependency relationships contain a cycle.
    DependencyCycle {
        /// Mods participating in, or blocked behind, the cycle.
        mods: Vec<ModId>,
    },
}

/// Complete deterministic resolution result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionReport {
    /// Profile that was inspected.
    pub profile: ProfileId,
    /// Enabled selections with dependencies before dependants.
    pub ordered: Vec<ResolvedSelection>,
    /// Blocking issues that must be corrected before planning.
    pub issues: Vec<ResolutionIssue>,
}

impl ResolutionReport {
    /// Returns whether this profile may proceed to patch planning.
    #[must_use]
    pub fn can_plan(&self) -> bool {
        self.issues.is_empty()
    }
}

/// Failure to inspect library state rather than a user-fixable resolution issue.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ResolverError {
    /// Library invariants were invalid.
    #[error(transparent)]
    InvalidLibrary(#[from] LibraryError),
    /// Requested profile does not exist.
    #[error("profile '{0}' does not exist")]
    UnknownProfile(ProfileId),
}

/// Stateless, game-independent profile resolver.
#[derive(Debug, Default)]
pub struct ProfileResolver;

impl ProfileResolver {
    /// Resolves one profile without reading packages or changing the filesystem.
    pub fn resolve(
        library: &ModLibrary,
        profile_id: ProfileId,
    ) -> Result<ResolutionReport, ResolverError> {
        library.validate()?;
        let profile = library
            .profiles
            .iter()
            .find(|profile| profile.id == profile_id)
            .ok_or(ResolverError::UnknownProfile(profile_id))?;

        let mut assigned = BTreeMap::<ModId, (&ProfileMod, &PackageRecord)>::new();
        for selection in &profile.mods {
            let package = package(library, &selection.package);
            assigned.insert(selection.package.mod_id.clone(), (selection, package));
        }
        let enabled = assigned
            .iter()
            .filter(|(_, (selection, _))| selection.enabled)
            .map(|(id, values)| (id.clone(), *values))
            .collect::<BTreeMap<_, _>>();

        let mut issues = Vec::new();
        let mut adjacency = enabled
            .keys()
            .cloned()
            .map(|id| (id, BTreeSet::new()))
            .collect::<BTreeMap<_, _>>();
        let mut indegree = enabled
            .keys()
            .cloned()
            .map(|id| (id, 0_usize))
            .collect::<BTreeMap<_, _>>();

        for (source_id, (_, source_package)) in &enabled {
            for dependency in &source_package.dependencies {
                let Some((dependency_selection, dependency_package)) =
                    assigned.get(&dependency.mod_id)
                else {
                    if !dependency.optional {
                        issues.push(ResolutionIssue::MissingDependency {
                            source: source_id.clone(),
                            dependency: dependency.mod_id.clone(),
                            requirement: dependency.requirement.clone(),
                        });
                    }
                    continue;
                };
                if !dependency_selection.enabled {
                    if !dependency.optional {
                        issues.push(ResolutionIssue::DisabledDependency {
                            source: source_id.clone(),
                            dependency: dependency.mod_id.clone(),
                        });
                    }
                    continue;
                }
                if !dependency
                    .requirement
                    .matches(&dependency_package.key.version)
                {
                    issues.push(ResolutionIssue::IncompatibleDependencyVersion {
                        source: source_id.clone(),
                        dependency: dependency.mod_id.clone(),
                        actual: dependency_package.key.version.clone(),
                        requirement: dependency.requirement.clone(),
                    });
                    continue;
                }
                if adjacency
                    .get_mut(&dependency.mod_id)
                    .expect("enabled dependency has a graph node")
                    .insert(source_id.clone())
                {
                    *indegree
                        .get_mut(source_id)
                        .expect("enabled source has an indegree") += 1;
                }
            }
        }

        let mut conflict_pairs = BTreeSet::new();
        for (source_id, (_, source_package)) in &enabled {
            for conflict in &source_package.conflicts {
                let Some((_, conflicting_package)) = enabled.get(&conflict.mod_id) else {
                    continue;
                };
                if conflict
                    .requirement
                    .matches(&conflicting_package.key.version)
                {
                    let pair = ordered_pair(source_id, &conflict.mod_id);
                    if conflict_pairs.insert(pair.clone()) {
                        issues.push(ResolutionIssue::DeclaredConflict {
                            first: pair.0,
                            second: pair.1,
                        });
                    }
                }
            }
        }

        let (ordered_ids, cycle) = topological_order(&enabled, &adjacency, indegree);
        if !cycle.is_empty() {
            issues.push(ResolutionIssue::DependencyCycle { mods: cycle });
        }
        let ordered = ordered_ids
            .into_iter()
            .enumerate()
            .map(|(effective_priority, id)| {
                let (selection, _) = enabled
                    .get(&id)
                    .expect("ordered ID belongs to enabled selections");
                ResolvedSelection {
                    package: selection.package.clone(),
                    variant_id: selection.variant_id.clone(),
                    priority: i32::try_from(effective_priority)
                        .expect("profile limits keep effective priority in i32 range"),
                    enabled_options: selection.enabled_options.clone(),
                }
            })
            .collect();

        Ok(ResolutionReport {
            profile: profile_id,
            ordered,
            issues,
        })
    }
}

type EnabledMap<'a> = BTreeMap<ModId, (&'a ProfileMod, &'a PackageRecord)>;

fn package<'a>(library: &'a ModLibrary, key: &PackageKey) -> &'a PackageRecord {
    library
        .packages
        .iter()
        .find(|package| &package.key == key)
        .expect("validated library contains every selected package")
}

fn ordered_pair(left: &ModId, right: &ModId) -> (ModId, ModId) {
    if left <= right {
        (left.clone(), right.clone())
    } else {
        (right.clone(), left.clone())
    }
}

fn topological_order(
    enabled: &EnabledMap<'_>,
    adjacency: &BTreeMap<ModId, BTreeSet<ModId>>,
    mut indegree: BTreeMap<ModId, usize>,
) -> (Vec<ModId>, Vec<ModId>) {
    let mut ready = BTreeSet::new();
    for (id, degree) in &indegree {
        if *degree == 0 {
            ready.insert(sort_key(enabled, id));
        }
    }
    let mut ordered = Vec::with_capacity(enabled.len());
    while let Some(key) = ready.pop_first() {
        let id = key.2;
        ordered.push(id.clone());
        for dependant in adjacency.get(&id).expect("every enabled mod has adjacency") {
            let degree = indegree
                .get_mut(dependant)
                .expect("every dependant has indegree");
            *degree -= 1;
            if *degree == 0 {
                ready.insert(sort_key(enabled, dependant));
            }
        }
    }

    let mut cycle = indegree
        .into_iter()
        .filter_map(|(id, degree)| (degree > 0).then_some(id))
        .collect::<Vec<_>>();
    cycle.sort();
    let already_ordered = ordered.iter().cloned().collect::<BTreeSet<_>>();
    let mut remainder = enabled
        .keys()
        .filter(|id| !already_ordered.contains(*id))
        .map(|id| sort_key(enabled, id))
        .collect::<Vec<_>>();
    remainder.sort();
    ordered.extend(remainder.into_iter().map(|key| key.2));
    (ordered, cycle)
}

fn sort_key(enabled: &EnabledMap<'_>, id: &ModId) -> (Reverse<i32>, PackageKey, ModId) {
    let (selection, _) = enabled
        .get(id)
        .expect("sort key belongs to enabled selections");
    // Bottom-ranked mods apply first; top-ranked mods apply last. Dependency
    // edges are still honored by the topological traversal.
    (
        Reverse(selection.priority),
        selection.package.clone(),
        id.clone(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::{EditionId, GameId};
    use moogle_library::{PackageConflict, PackageDependency, PackageRecord, PackageVariant};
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
}
