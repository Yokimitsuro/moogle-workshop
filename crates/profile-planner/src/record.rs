//! What the library keeps about a package.

use moogle_library::{
    PackageConflict, PackageDependency, PackageKey, PackageOption, PackageRecord, PackageVariant,
};
use moogle_mod_package::{ModPackage, VariantManifest};

#[must_use]
pub fn package_record(package: &ModPackage) -> PackageRecord {
    let manifest = package.manifest();
    PackageRecord {
        key: PackageKey {
            mod_id: manifest.id.clone(),
            version: manifest.version.clone(),
        },
        path: package.path().to_path_buf(),
        name: manifest.name.clone(),
        authors: manifest.authors.clone(),
        dependencies: manifest
            .dependencies
            .iter()
            .map(|dependency| PackageDependency {
                mod_id: dependency.id.clone(),
                requirement: dependency.requirement.clone(),
                optional: dependency.optional,
                url: dependency.url.clone(),
            })
            .collect(),
        conflicts: manifest
            .conflicts
            .iter()
            .map(|conflict| PackageConflict {
                mod_id: conflict.id.clone(),
                requirement: conflict.requirement.clone(),
            })
            .collect(),
        variants: manifest.variants.iter().map(variant_record).collect(),
    }
}

fn variant_record(variant: &VariantManifest) -> PackageVariant {
    let options = variant
        .optional_groups
        .iter()
        .map(|group| PackageOption {
            id: group.id.clone(),
            name: group.name.clone(),
            operation_count: group.operations.len(),
            group: group.only_one_of.clone(),
        })
        .collect::<Vec<_>>();
    let optional = options.iter().map(|option| option.operation_count);
    PackageVariant {
        id: variant.id.clone(),
        games: variant.games.clone(),
        editions: variant.editions.clone(),
        operation_count: variant.operations.len() + optional.sum::<usize>(),
        options,
    }
}
