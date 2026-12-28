//! Reads a `.khmod` package.

use moogle_mod_package::{ModPackage, PackageLimits};
use std::path::Path;

use crate::Result;

pub fn inspect(path: &Path) -> Result<()> {
    let package = ModPackage::open(path, &PackageLimits::default())?;
    let manifest = package.manifest();
    println!("{} {}", manifest.id, manifest.version);
    println!("Name: {}", manifest.name);
    println!("Authors: {}", manifest.authors.join(", "));
    println!("Variants: {}", manifest.variants.len());
    for variant in &manifest.variants {
        println!(
            "- {}: {} game(s), {} operation(s)",
            variant.id,
            variant.games.len(),
            variant.operations.len()
        );
    }
    Ok(())
}

pub fn verify(path: &Path) -> Result<()> {
    let package = ModPackage::open(path, &PackageLimits::default())?;
    package.verify_all()?;
    println!(
        "Verified {} {} ({})",
        package.manifest().id,
        package.manifest().version,
        package.path().display()
    );
    Ok(())
}
