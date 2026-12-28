//! Changes to the entries of an archive.

use moogle_domain::{ArchiveEntryAction, ArchiveEntrySelector, ArchiveFormat, PatchAction};
use moogle_mod_package::{ManifestError, ModPackage, PackageError, PackageLimits};
use tempfile::TempDir;

use crate::fixture::{digest, first_action, verified_package, write_package};

fn recipe_manifest(version: u32, nested: &str) -> String {
    let first = digest(b"first");
    let second = digest(b"second");
    format!(
        r#"format_version = {version}
id = "example.recipe"
name = "Synthetic recipe"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2"]

[[variants.operations]]
kind = "transform"
target = {{ path = "obj/example.bar" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "position", position = 1 }}
action = {{ kind = "replace", source = "content/first.bin", size = 5, sha256 = "{first}" }}

{nested}
"#
    )
    .replace("SECOND_DIGEST", &second.to_string())
}

#[test]
fn version_two_recipe_parses_recursively_and_verifies_every_leaf() {
    let directory = TempDir::new().unwrap();
    let nested = r#"[[variants.operations.recipe.entries]]
selector = { by = "position", position = 2 }

[variants.operations.recipe.entries.action]
kind = "transform"

[variants.operations.recipe.entries.action.recipe]
format = "bar_v1_player"

[[variants.operations.recipe.entries.action.recipe.entries]]
selector = { by = "named", kind = 7, name = "tex" }
action = { kind = "replace", source = "content/second.bin", size = 6, sha256 = "SECOND_DIGEST" }
"#;
    let package = verified_package(
        &directory,
        &recipe_manifest(2, nested),
        &[
            ("content/first.bin", b"first"),
            ("content/second.bin", b"second"),
        ],
    );
    let PatchAction::Transform(recipe) = first_action(&package) else {
        panic!("expected native archive recipe");
    };
    assert_eq!(recipe.format, ArchiveFormat::BarV1);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Position(1)
    );
    let ArchiveEntryAction::Transform(nested) = &recipe.entries[1].action else {
        panic!("expected nested recipe");
    };
    assert_eq!(nested.format, ArchiveFormat::BarV1Player);
    assert_eq!(
        nested.entries[0].selector,
        ArchiveEntrySelector::Named {
            kind: 7,
            name: [b't', b'e', b'x', 0],
        }
    );
}

#[test]
fn imgz_recipe_accepts_only_indexed_replacements() {
    let directory = TempDir::new().unwrap();
    let image = b"synthetic image";
    let text = format!(
        r#"format_version = 2
id = "example.imgz"
name = "IMGZ fixture"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "transform"
target = {{ path = "image/example.imz" }}

[variants.operations.recipe]
format = "imgz"

[[variants.operations.recipe.entries]]
selector = {{ by = "position", position = 3 }}
action = {{ kind = "replace", source = "content/image.imd", size = {}, sha256 = "{}" }}
"#,
        image.len(),
        digest(image)
    );
    let package = verified_package(
        &directory,
        &text,
        &[("content/image.imd", image.as_slice())],
    );
    let PatchAction::Transform(recipe) = first_action(&package) else {
        panic!("expected IMGZ recipe");
    };
    assert_eq!(recipe.format, ArchiveFormat::Imgz);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Position(3)
    );

    let invalid = text.replace(
        "selector = { by = \"position\", position = 3 }",
        "selector = { by = \"named\", kind = 7, name = \"tex\" }",
    );
    let path = write_package(
        &directory,
        &invalid,
        &[("content/image.imd", image.as_slice())],
    );
    assert!(matches!(
        ModPackage::open(path, &PackageLimits::default()),
        Err(PackageError::Manifest(ManifestError::InvalidImgzRecipe))
    ));
}

#[test]
fn bbs_arc_recipe_accepts_only_names_and_nested_bbs_arc_actions() {
    let directory = TempDir::new().unwrap();
    let payload = b"synthetic BBS ARC entry";
    let text = format!(
        r#"format_version = 2
id = "example.bbs-arc"
name = "BBS ARC fixture"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "bbs-pc"
games = ["kh-birth-by-sleep-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "transform"
target = {{ path = "arc/example.arc", partition = "bbs_first" }}

[variants.operations.recipe]
format = "bbs_arc"

[[variants.operations.recipe.entries]]
selector = {{ by = "name", name = "entry.bin" }}
action = {{ kind = "replace", source = "content/entry.bin", size = {}, sha256 = "{}" }}
"#,
        payload.len(),
        digest(payload)
    );
    let package = verified_package(
        &directory,
        &text,
        &[("content/entry.bin", payload.as_slice())],
    );
    let PatchAction::Transform(recipe) = first_action(&package) else {
        panic!("expected BBS ARC recipe");
    };
    assert_eq!(recipe.format, ArchiveFormat::BbsArc);
    assert_eq!(
        recipe.entries[0].selector,
        ArchiveEntrySelector::Name("entry.bin".into())
    );

    let invalid = text.replace(
        "selector = { by = \"name\", name = \"entry.bin\" }",
        "selector = { by = \"position\", position = 0 }",
    );
    let path = write_package(
        &directory,
        &invalid,
        &[("content/entry.bin", payload.as_slice())],
    );
    assert!(matches!(
        ModPackage::open(path, &PackageLimits::default()),
        Err(PackageError::Manifest(ManifestError::InvalidBbsArcRecipe))
    ));

    let invalid = text.replace("format = \"bbs_arc\"", "format = \"bar_v1\"");
    let path = write_package(
        &directory,
        &invalid,
        &[("content/entry.bin", payload.as_slice())],
    );
    assert!(matches!(
        ModPackage::open(path, &PackageLimits::default()),
        Err(PackageError::Manifest(ManifestError::InvalidBarRecipe))
    ));
}

#[test]
fn recipes_require_v2_and_reject_duplicate_or_invalid_selectors() {
    let directory = TempDir::new().unwrap();
    let v1 = write_package(
        &directory,
        &recipe_manifest(1, ""),
        &[("content/first.bin", b"first")],
    );
    assert!(matches!(
        ModPackage::open(v1, &PackageLimits::default()),
        Err(PackageError::Manifest(
            moogle_mod_package::ManifestError::RecipeRequiresVersion2
        ))
    ));

    let duplicate = r#"[[variants.operations.recipe.entries]]
selector = { by = "position", position = 1 }
action = { kind = "replace", source = "content/second.bin", size = 6, sha256 = "SECOND_DIGEST" }
"#;
    let duplicate_path = write_package(
        &directory,
        &recipe_manifest(2, duplicate),
        &[
            ("content/first.bin", b"first"),
            ("content/second.bin", b"second"),
        ],
    );
    assert!(matches!(
        ModPackage::open(duplicate_path, &PackageLimits::default()),
        Err(PackageError::Manifest(
            moogle_mod_package::ManifestError::DuplicateRecipeSelector
        ))
    ));
}
