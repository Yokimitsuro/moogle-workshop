//! The packages that a profile uses.

use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_domain::{ContentRef, Digest};
use moogle_mod_package::{ModPackage, VariantManifest};
use std::io::Write;

use crate::error::ProfilePlanningError;

/// The adapters read the files of the mods from here.
#[derive(Debug, Default)]
pub struct ProfilePackages(Vec<Selected>);

#[derive(Debug)]
struct Selected {
    package: ModPackage,
    variant: usize,
}

impl Selected {
    fn variant(&self) -> &VariantManifest {
        &self.package.manifest().variants[self.variant]
    }
}

impl ProfilePackages {
    pub fn add(
        &mut self,
        package: ModPackage,
        variant_id: &str,
    ) -> Result<(), ProfilePlanningError> {
        let manifest = package.manifest();
        let variant = manifest
            .variants
            .iter()
            .position(|variant| variant.id == variant_id)
            .ok_or_else(|| ProfilePlanningError::MissingVariant {
                mod_id: manifest.id.clone(),
                version: manifest.version.clone(),
                variant_id: variant_id.to_owned(),
            })?;
        self.0.push(Selected { package, variant });
        Ok(())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Reads the files of the mods that `is_used` accepts. If `progress` returns `false`, it
    /// stops.
    pub fn verify(
        &self,
        is_used: &dyn Fn(Digest) -> bool,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> Result<(), ProfilePlanningError> {
        for package in self.0.iter().map(|selected| &selected.package) {
            package.verify_some(is_used, progress).map_err(|source| {
                ProfilePlanningError::PackageAccess {
                    mod_id: package.manifest().id.clone(),
                    version: package.manifest().version.clone(),
                    source: Box::new(source),
                }
            })?;
        }
        Ok(())
    }

    /// Some mods only work with one version of the game. A mod for one store is never
    /// accepted, because nothing proves which store the game came from.
    pub fn check_installation(&self, fingerprint: &str) -> Result<(), ProfilePlanningError> {
        for variant in self.0.iter().map(Selected::variant) {
            if !variant.stores.is_empty() {
                return Err(ProfilePlanningError::StoreRestricted);
            }
            if !variant.builds.is_empty()
                && !variant.builds.iter().any(|build| build == fingerprint)
            {
                return Err(ProfilePlanningError::OtherBuild);
            }
        }
        Ok(())
    }
}

impl ContentProvider for ProfilePackages {
    fn copy_to(&self, content: &ContentRef, writer: &mut dyn Write) -> Result<(), AdapterError> {
        self.0
            .iter()
            .map(|selected| &selected.package)
            .find(|package| package.manifest().id == content.package)
            .ok_or_else(|| AdapterError::Other("Resolved package missing".into()))?
            .copy_content_to(content, writer)
            .map_err(|error| AdapterError::Other(error.to_string()))
    }
}
