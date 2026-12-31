//! Changes that the user turns on.

use moogle_mod_package::{ManifestError, ModPackage, PackageError, PackageLimits};
use tempfile::TempDir;

use crate::fixture::{CONTENT, digest, verified_package, write_package};

#[test]
fn version_three_preserves_verified_optional_operation_groups() {
    let directory = TempDir::new().unwrap();
    let text = format!(
        r#"format_version = 3
id = "example.optional"
name = "Optional package"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh1-pc"
games = ["kh1-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.optional_groups]]
id = "extra-audio"
name = "Extra audio"

[[variants.optional_groups.operations]]
kind = "replace"
target = {{ path = "sound/extra.bin" }}
source = "content/extra.bin"
size = {}
sha256 = "{}"
"#,
        CONTENT.len(),
        digest(CONTENT),
    );
    let package = verified_package(&directory, &text, &[("content/extra.bin", CONTENT)]);
    let variant = &package.manifest().variants[0];
    assert!(variant.operations.is_empty());
    assert_eq!(variant.optional_groups.len(), 1);
    assert_eq!(variant.optional_groups[0].id, "extra-audio");
    assert_eq!(variant.optional_groups[0].operations.len(), 1);
}

#[test]
fn optional_groups_fail_closed_before_version_three() {
    let directory = TempDir::new().unwrap();
    let text = format!(
        r#"format_version = 2
id = "example.optional"
name = "Optional package"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh1-pc"
games = ["kh1-final-mix"]

[[variants.optional_groups]]
id = "extra-audio"
name = "Extra audio"

[[variants.optional_groups.operations]]
kind = "replace"
target = {{ path = "sound/extra.bin" }}
source = "content/extra.bin"
size = {}
sha256 = "{}"
"#,
        CONTENT.len(),
        digest(CONTENT),
    );
    let path = write_package(&directory, &text, &[("content/extra.bin", CONTENT)]);
    assert!(matches!(
        ModPackage::open(path, &PackageLimits::default()),
        Err(PackageError::Manifest(
            ManifestError::OptionalGroupsRequireVersion3
        ))
    ));
}

#[test]
fn an_option_can_replace_a_file_since_version_five() {
    let operation = |group: &str| {
        format!(
            r#"
[[variants.{group}operations]]
kind = "replace"
target = {{ path = "image/crown.dds" }}
source = "content/crown.dds"
size = {}
sha256 = "{}"
"#,
            CONTENT.len(),
            digest(CONTENT),
        )
    };
    let open = |version: u32, repeated: &str| {
        let directory = TempDir::new().unwrap();
        let text = format!(
            r#"format_version = {version}
id = "example.optional"
name = "Optional package"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "ddd-pc"
games = ["kh-dream-drop-distance-hd"]
{}
[[variants.optional_groups]]
id = "gold"
name = "Gold"
{}{repeated}"#,
            operation(""),
            operation("optional_groups."),
        );
        let path = write_package(&directory, &text, &[("content/crown.dds", CONTENT)]);
        ModPackage::open(path, &PackageLimits::default())
    };
    assert!(open(5, "").is_ok());
    for result in [open(4, ""), open(5, &operation("optional_groups."))] {
        assert!(matches!(
            result,
            Err(PackageError::Manifest(
                ManifestError::DuplicateTarget { .. }
            ))
        ));
    }
}

#[test]
fn options_that_exclude_each_other_need_version_six() {
    let directory = TempDir::new().unwrap();
    let text = |version: u32| {
        format!(
            r#"format_version = {version}
id = "example.optional"
name = "Optional package"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh1-pc"
games = ["kh1-final-mix"]

[[variants.optional_groups]]
id = "spanish"
name = "Spanish"
only_one_of = "Opening song"

[[variants.optional_groups.operations]]
kind = "replace"
target = {{ path = "sound/extra.bin" }}
source = "content/extra.bin"
size = {}
sha256 = "{}"
"#,
            CONTENT.len(),
            digest(CONTENT),
        )
    };
    let package = verified_package(&directory, &text(6), &[("content/extra.bin", CONTENT)]);
    let option = &package.manifest().variants[0].optional_groups[0];
    assert_eq!(option.only_one_of.as_deref(), Some("Opening song"));

    let path = write_package(&directory, &text(5), &[("content/extra.bin", CONTENT)]);
    assert!(matches!(
        ModPackage::open(path, &PackageLimits::default()),
        Err(PackageError::Manifest(
            ManifestError::OnlyOneOfRequiresVersion6
        ))
    ));
}

#[test]
fn a_dependency_can_say_where_it_is() {
    let directory = TempDir::new().unwrap();
    let text = |version: u32, url: &str| {
        format!(
            r#"format_version = {version}
id = "example.mod"
name = "Mod"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[dependencies]]
id = "example.base"
requirement = "*"
url = "{url}"

[[variants]]
id = "kh1-pc"
games = ["kh1-final-mix"]

[[variants.operations]]
kind = "replace"
target = {{ path = "sound/extra.bin" }}
source = "content/extra.bin"
size = {}
sha256 = "{}"
"#,
            CONTENT.len(),
            digest(CONTENT),
        )
    };
    let open = |version, url| {
        let path = write_package(
            &directory,
            &text(version, url),
            &[("content/extra.bin", CONTENT)],
        );
        ModPackage::open(path, &PackageLimits::default())
    };
    let page = "https://github.com/author/base";
    let package = open(6, page).unwrap();
    assert_eq!(
        package.manifest().dependencies[0].url.as_deref(),
        Some(page)
    );
    assert!(matches!(
        open(5, page),
        Err(PackageError::Manifest(
            ManifestError::DependencyUrlRequiresVersion6
        ))
    ));
    for wrong in [
        "http://github.com/a/b",
        "javascript:alert(1)",
        "https://a b",
    ] {
        assert!(matches!(
            open(6, wrong),
            Err(PackageError::Manifest(ManifestError::InvalidDependencyUrl(
                _
            )))
        ));
    }
}
