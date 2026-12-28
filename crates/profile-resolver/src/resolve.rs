//! Looks for the dependencies and conflicts of the enabled mods.

use moogle_domain::{ModId, ProfileId};
use moogle_library::{LibraryError, ModLibrary, PackageDependency, PackageRecord, ProfileMod};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

use crate::order::Dependencies;
use crate::report::{ResolutionIssue, ResolutionReport, ResolvedSelection};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ResolverError {
    #[error(transparent)]
    InvalidLibrary(#[from] LibraryError),
    #[error("profile '{0}' does not exist")]
    UnknownProfile(ProfileId),
}

#[derive(Debug, Default)]
pub struct ProfileResolver;

/// A mod of the profile, and its package.
type Assigned<'a> = (&'a ProfileMod, &'a PackageRecord);

impl ProfileResolver {
    /// It only needs the library, and does not open the packages.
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
        let assigned = profile
            .mods
            .iter()
            .map(|selection| (&selection.package.mod_id, assigned(library, selection)))
            .collect::<BTreeMap<_, _>>();
        let mut enabled = assigned.clone();
        enabled.retain(|_, (selection, _)| selection.enabled);

        let mut issues = Vec::new();
        let selections = enabled.values().map(|(selection, _)| *selection);
        let mut dependencies = Dependencies::new(selections);
        for (id, (_, package)) in &enabled {
            for dependency in &package.dependencies {
                match find_dependency(&assigned, id, dependency) {
                    Ok(true) => dependencies.add(id, &dependency.mod_id),
                    Ok(false) => {}
                    Err(issue) => issues.push(issue),
                }
            }
        }
        issues.extend(conflicts(&enabled));
        let (order, cycle) = dependencies.order();
        if !cycle.is_empty() {
            issues.push(ResolutionIssue::DependencyCycle { mods: cycle });
        }
        let ordered = (0..)
            .zip(order)
            .map(|(priority, selection)| ResolvedSelection {
                package: selection.package.clone(),
                variant_id: selection.variant_id.clone(),
                priority,
                enabled_options: selection.enabled_options.clone(),
            })
            .collect();
        Ok(ResolutionReport {
            profile: profile_id,
            ordered,
            issues,
        })
    }
}

fn assigned<'a>(library: &'a ModLibrary, selection: &'a ProfileMod) -> Assigned<'a> {
    let package = library
        .packages
        .iter()
        .find(|package| package.key == selection.package)
        .expect("validated library contains every selected package");
    (selection, package)
}

/// Returns `false` if it is optional and it is not used.
fn find_dependency(
    assigned: &BTreeMap<&ModId, Assigned<'_>>,
    source: &ModId,
    wanted: &PackageDependency,
) -> Result<bool, ResolutionIssue> {
    let source = source.clone();
    let dependency = wanted.mod_id.clone();
    let requirement = wanted.requirement.clone();
    let found = assigned.get(&wanted.mod_id);
    match found {
        Some((selection, package)) if selection.enabled => {
            let actual = &package.key.version;
            if requirement.matches(actual) {
                return Ok(true);
            }
            Err(ResolutionIssue::IncompatibleDependencyVersion {
                source,
                dependency,
                actual: actual.clone(),
                requirement,
            })
        }
        _ if wanted.optional => Ok(false),
        Some(_) => Err(ResolutionIssue::DisabledDependency { source, dependency }),
        None => Err(ResolutionIssue::MissingDependency {
            source,
            dependency,
            requirement,
        }),
    }
}

/// Each pair is reported once, even if both mods declare it.
fn conflicts(enabled: &BTreeMap<&ModId, Assigned<'_>>) -> Vec<ResolutionIssue> {
    let mut known = BTreeSet::new();
    let mut issues = Vec::new();
    for (&id, (_, package)) in enabled {
        for conflict in &package.conflicts {
            let Some((_, other)) = enabled.get(&conflict.mod_id) else {
                continue;
            };
            let pair = (id.min(&conflict.mod_id), id.max(&conflict.mod_id));
            if conflict.requirement.matches(&other.key.version) && known.insert(pair) {
                issues.push(ResolutionIssue::DeclaredConflict {
                    first: pair.0.clone(),
                    second: pair.1.clone(),
                });
            }
        }
    }
    issues
}
