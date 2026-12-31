//! A new version of a mod takes the place of the ones before it.

use moogle_domain::ProfileId;
use std::collections::BTreeSet;

use crate::error::LibraryError;
use crate::library::ModLibrary;
use crate::package::{PackageKey, PackageOption, PackageRecord, PackageVariant};
use crate::profile::{ModProfile, ProfileMod};
use crate::validate::{validate_variant_edition, validate_variant_game};

/// What changed when a version took the place of the others.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplacedReleases {
    /// Profiles that had another version and now have this one.
    pub profiles: Vec<ProfileId>,
    /// The versions that are not in the library any more.
    pub packages: Vec<PackageRecord>,
}

impl ModLibrary {
    /// Every profile with another version of the mod gets this one, and the versions that are
    /// left without use are removed.
    ///
    /// In each profile the mod keeps its place, whether it is on, and the options that the new
    /// version still has. If the new version does not work in a profile, it keeps the old one.
    pub fn replace_other_releases(
        &mut self,
        key: &PackageKey,
    ) -> Result<ReplacedReleases, LibraryError> {
        let package = self.package(key)?.clone();
        let mut candidate = self.clone();
        let mut replaced = ReplacedReleases::default();
        for profile in &mut candidate.profiles {
            let Some(index) = profile.mods.iter().position(|selection| {
                selection.package.mod_id == key.mod_id && selection.package != *key
            }) else {
                continue;
            };
            let selection = &profile.mods[index];
            let Some(variant) = same_variant(&package, selection, profile) else {
                continue;
            };
            let old = self.package(&selection.package)?;
            let options = kept_options(old, selection, variant);
            let selection = &mut profile.mods[index];
            selection.package = key.clone();
            selection.variant_id.clone_from(&variant.id);
            selection.enabled_options = options;
            replaced.profiles.push(profile.id);
        }
        let used: BTreeSet<_> = candidate
            .profiles
            .iter()
            .flat_map(|profile| &profile.mods)
            .map(|selection| selection.package.clone())
            .collect();
        candidate.packages.retain(|package| {
            let stays = package.key.mod_id != key.mod_id
                || package.key == *key
                || used.contains(&package.key);
            if !stays {
                replaced.packages.push(package.clone());
            }
            stays
        });
        candidate.validate()?;
        *self = candidate;
        Ok(replaced)
    }
}

/// The variant that continues the one of the profile. Its name can change between versions, and
/// then there must be only one that works.
fn same_variant<'a>(
    package: &'a PackageRecord,
    selection: &ProfileMod,
    profile: &ModProfile,
) -> Option<&'a PackageVariant> {
    let mut variants = package.variants.iter().filter(|variant| {
        validate_variant_edition(variant, &profile.edition).is_ok()
            && validate_variant_game(variant, profile.game.as_ref()).is_ok()
    });
    let same = |variant: &&PackageVariant| variant.id == selection.variant_id;
    if let Some(variant) = variants.clone().find(same) {
        return Some(variant);
    }
    match (variants.next(), variants.next()) {
        (Some(variant), None) => Some(variant),
        _ => None,
    }
}

/// The options that were on and still exist. They are found by name, because the identifier can
/// be only the place of the option inside the mod, and a new version can move it.
fn kept_options(
    old: &PackageRecord,
    selection: &ProfileMod,
    variant: &PackageVariant,
) -> BTreeSet<String> {
    let old_options = old
        .variants
        .iter()
        .filter(|variant| variant.id == selection.variant_id)
        .flat_map(|variant| &variant.options)
        .filter(|option| selection.enabled_options.contains(&option.id));
    let mut kept = Vec::<&PackageOption>::new();
    for option in old_options.filter_map(|option| same_option(option, &variant.options)) {
        // The new version can put in a group two options that were free before.
        if !kept.iter().any(|other| option.excludes(other)) {
            kept.push(option);
        }
    }
    kept.iter().map(|option| option.id.clone()).collect()
}

/// Several options can have the same name. Then only the one with the same identifier is safe.
fn same_option<'a>(old: &PackageOption, options: &'a [PackageOption]) -> Option<&'a PackageOption> {
    let mut named = options.iter().filter(|option| option.name == old.name);
    if let Some(option) = named.clone().find(|option| option.id == old.id) {
        return Some(option);
    }
    match (named.next(), named.next()) {
        (Some(option), None) => Some(option),
        _ => None,
    }
}
