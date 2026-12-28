use moogle_domain::{
    ArchiveEntryAction, ArchiveEntrySelector, ArchiveFormat, AssetTarget, ContentRef, Digest,
    PatchAction,
};
use moogle_mod_package::{
    MANIFEST_NAME, ManifestError, ModManifest, ModPackage, PackageError, PackageLimits,
};
use sha2::{Digest as ShaDigest, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use tempfile::TempDir;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

const CONTENT: &[u8] = b"synthetic replacement";

#[test]
fn presentation_is_optional_and_media_never_becomes_patch_content() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len()).replace(
        "name = \"Synthetic package\"",
        "name = \"Synthetic package\"\ndescription = \"Author description\"",
    );
    let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    header.extend(1_u32.to_be_bytes());
    header.extend(1_u32.to_be_bytes());
    header.resize(64, 0);
    let path = write_package(
        &directory,
        &text,
        &[
            ("content/example.bin", CONTENT),
            ("media/icon.png", &header),
            ("media/preview.png", &header),
            ("media/bad.jpg", b"<script>not an image</script>"),
        ],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    let basic = package.presentation(false).unwrap();
    assert_eq!(basic.description.as_deref(), Some("Author description"));
    assert!(basic.icon.is_some());
    assert!(basic.previews.is_empty());
    let full = package.presentation(true).unwrap();
    assert_eq!(full.previews.len(), 1);
    assert_eq!(package.manifest().variants[0].operations.len(), 1);
}

#[test]
fn verification_reports_completed_content_only_after_integrity_check() {
    let directory = TempDir::new().unwrap();
    let path = write_package(
        &directory,
        &manifest(digest(CONTENT), CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    let events = std::cell::RefCell::new(Vec::new());
    package
        .verify_all_with_progress(&|completed, total| events.borrow_mut().push((completed, total)))
        .unwrap();
    assert_eq!(*events.borrow(), vec![(0, 1), (1, 1)]);

    let path = write_package(
        &directory,
        &manifest(digest(b"wrong digest"), CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    events.borrow_mut().clear();
    assert!(
        package
            .verify_all_with_progress(&|completed, total| events
                .borrow_mut()
                .push((completed, total)))
            .is_err()
    );
    assert_eq!(*events.borrow(), vec![(0, 1)]);
}

#[test]
fn icon_reader_accepts_bounded_large_artwork_without_substituting_previews() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len());
    let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    header.extend(1024_u32.to_be_bytes());
    header.extend(1024_u32.to_be_bytes());
    let mut icon = header.clone();
    // Pseudorandom padding avoids turning this header-only fixture into a ZIP bomb.
    let mut seed = 0x12345678_u32;
    while icon.len() < 1_752_095 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        icon.push(seed as u8);
    }
    let path = write_package(
        &directory,
        &text,
        &[
            ("content/example.bin", CONTENT),
            ("media/icon.png", &icon),
            ("media/preview.png", &header),
        ],
    );
    let package = ModPackage::open(&path, &PackageLimits::default()).unwrap();
    assert_eq!(
        package.presentation(false).unwrap().icon.unwrap().name,
        "media/icon.png"
    );
    let path = write_package(
        &directory,
        &text,
        &[
            ("content/example.bin", CONTENT),
            ("media/preview.png", &header),
        ],
    );
    let package = ModPackage::open(&path, &PackageLimits::default()).unwrap();
    let basic = package.presentation(false).unwrap();
    assert!(basic.icon.is_none());
    assert!(basic.previews.is_empty());
    let full = package.presentation(true).unwrap();
    assert!(full.icon.is_none());
    assert_eq!(full.previews.len(), 1);
}

fn digest(bytes: &[u8]) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    Digest::new(hasher.finalize().into())
}

fn manifest(expected_digest: Digest, size: usize) -> String {
    format!(
        r#"format_version = 1
id = "example.synthetic"
name = "Synthetic package"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2"]
editions = ["pc"]
stores = ["steam", "epic"]

[[variants.operations]]
kind = "replace"
target = {{ path = "obj/example.bin" }}
source = "content/example.bin"
size = {size}
sha256 = "{expected_digest}"
"#
    )
}

fn write_package(directory: &TempDir, manifest_text: &str, entries: &[(&str, &[u8])]) -> PathBuf {
    let path = directory.path().join("test.khmod");
    let file = File::create(&path).expect("create synthetic package");
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer
        .start_file(MANIFEST_NAME, options)
        .expect("write manifest entry");
    writer
        .write_all(manifest_text.as_bytes())
        .expect("write manifest");
    for (name, bytes) in entries {
        writer
            .start_file(*name, options)
            .expect("write synthetic entry");
        writer.write_all(bytes).expect("write synthetic content");
    }
    writer.finish().expect("finish synthetic package");
    path
}

#[test]
fn default_limits_accept_large_normalized_operation_inventories() {
    let directory = TempDir::new().unwrap();
    let expected_digest = digest(CONTENT);
    let mut text = r#"format_version = 1
id = "example.large-inventory"
name = "Large inventory fixture"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2"]
editions = ["pc"]
stores = ["steam", "epic"]
"#
    .to_owned();
    for index in 0..5_000 {
        text.push_str(&format!(
            r#"
[[variants.operations]]
kind = "replace"
target = {{ path = "obj/large-inventory-{index:05}.bin" }}
source = "content/example.bin"
size = {}
sha256 = "{}"
"#,
            CONTENT.len(),
            expected_digest
        ));
    }
    assert!(text.len() > 1024 * 1024);

    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);
    let package = ModPackage::open(&path, &PackageLimits::default()).unwrap();
    assert_eq!(package.manifest().variants[0].operations.len(), 5_000);

    let one_mib_limit = PackageLimits {
        max_manifest_bytes: 1024 * 1024,
        ..PackageLimits::default()
    };
    assert!(matches!(
        ModPackage::open(path, &one_mib_limit),
        Err(PackageError::ManifestTooLarge { .. })
    ));
}

fn first_content(manifest: &ModManifest) -> ContentRef {
    match manifest.variants[0].operations[0].action(&manifest.id) {
        PatchAction::Replace(content) => content,
        _ => panic!("fixture should contain a replacement"),
    }
}

#[test]
fn version_four_copies_original_assets_without_package_content() {
    let directory = TempDir::new().unwrap();
    let manifest = r#"format_version = 4
id = "example.original-copy"
name = "Original copy fixture"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2"]
editions = ["pc"]
stores = ["steam", "epic"]

[[variants.operations]]
kind = "copy_original"
target = { path = "obj/destination.bin" }
source = { path = "obj/original.bin" }
"#;
    let path = write_package(&directory, manifest, &[]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    assert!(matches!(
        package.manifest().variants[0].operations[0].action(&package.manifest().id),
        PatchAction::CopyOriginal(AssetTarget::Path(path))
            if path.as_str() == "obj/original.bin"
    ));

    let old_manifest = manifest.replacen("format_version = 4", "format_version = 3", 1);
    let old_path = write_package(&directory, &old_manifest, &[]);
    assert!(matches!(
        ModPackage::open(old_path, &PackageLimits::default()),
        Err(PackageError::Manifest(
            ManifestError::OriginalCopyRequiresVersion4
        ))
    ));
}

#[test]
fn path_target_preserves_an_optional_storage_partition() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len())
        .replace("format_version = 1", "format_version = 2")
        .replace(
            "target = { path = \"obj/example.bin\" }",
            "target = { path = \"obj/example.bin\", partition = \"kh2_fifth\" }",
        );
    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    assert!(matches!(
        package.manifest().variants[0].operations[0].target(),
        AssetTarget::PartitionedPath { partition, path }
            if partition.as_str() == "kh2_fifth" && path.as_str() == "obj/example.bin"
    ));
    package.verify_all().unwrap();
}

#[test]
fn path_target_rejects_an_unsafe_storage_partition() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len()).replace(
        "target = { path = \"obj/example.bin\" }",
        "target = { path = \"obj/example.bin\", partition = \"../kh2_fifth\" }",
    );
    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);
    assert!(ModPackage::open(path, &PackageLimits::default()).is_err());
}

#[test]
fn version_one_rejects_partitioned_path_targets() {
    let directory = TempDir::new().unwrap();
    let text = manifest(digest(CONTENT), CONTENT.len()).replace(
        "target = { path = \"obj/example.bin\" }",
        "target = { path = \"obj/example.bin\", partition = \"kh2_fifth\" }",
    );
    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);
    assert!(matches!(
        ModPackage::open(path, &PackageLimits::default()),
        Err(PackageError::Manifest(
            ManifestError::PartitionRequiresVersion2
        ))
    ));
}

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
    let path = write_package(
        &directory,
        &recipe_manifest(2, nested),
        &[
            ("content/first.bin", b"first"),
            ("content/second.bin", b"second"),
        ],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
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
    let path = write_package(
        &directory,
        &text,
        &[("content/image.imd", image.as_slice())],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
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
    let path = write_package(
        &directory,
        &text,
        &[("content/entry.bin", payload.as_slice())],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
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

#[test]
fn version_two_list_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"2: { ItemId: 347 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.list-patch"
name = "Synthetic list patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2"]

[[variants.operations]]
kind = "transform"
target = {{ path = "system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "trsr" }}
action = {{ kind = "list_patch", table = "kh2_treasure", source = "content/treasures.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/treasures.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Treasure,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_root_object_list_patch_verifies_its_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"1: { ModelName: CHANGED }";
    let manifest = format!(
        r#"format_version = 2
id = "example.object-list-patch"
name = "Synthetic object list patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "list_patch"
target = {{ path = "00objentry.bin" }}
table = "kh2_object_entry"
source = "content/objects.yml"
size = {}
sha256 = "{}"
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/objects.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    assert!(matches!(
        package.manifest().variants[0].operations[0].action(&package.manifest().id),
        PatchAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2ObjectEntry,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_root_selection_patch_verifies_its_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Id: 1, ChoiceNum: 0 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.selection-list-patch"
name = "Synthetic selection list patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "list_patch"
target = {{ path = "14mission.bin" }}
table = "kh2_selection"
source = "content/selections.yml"
size = {}
sha256 = "{}"
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/selections.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    assert!(matches!(
        package.manifest().variants[0].operations[0].action(&package.manifest().id),
        PatchAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Selection,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_root_jigsaw_patch_verifies_its_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Picture: Heart, Part: 1, Text: 100 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.jigsaw-list-patch"
name = "Synthetic jigsaw list patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "list_patch"
target = {{ path = "15jigsaw.bin" }}
table = "kh2_jigsaw"
source = "content/jigsaw.yml"
size = {}
sha256 = "{}"
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/jigsaw.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    assert!(matches!(
        package.manifest().variants[0].operations[0].action(&package.manifest().id),
        PatchAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Jigsaw,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_form_level_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"Final: [{ FormId: 5, FormLevel: 1, Ability: 578 }]";
    let manifest = format!(
        r#"format_version = 2
id = "example.form-level-patch"
name = "Synthetic form-level patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "fmlv" }}
action = {{ kind = "list_patch", table = "kh2_form_level", source = "content/fmlv.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/fmlv.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2FormLevel,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_level_params_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Level: 2, Strength: 45 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.level-params-patch"
name = "Synthetic level-parameter patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "lvpm" }}
action = {{ kind = "list_patch", table = "kh2_level_params", source = "content/lvpm.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/lvpm.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2LevelParams,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_level_up_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"Sora: { 2: { Character: Sora, Level: 2, Exp: 100 } }";
    let manifest = format!(
        r#"format_version = 2
id = "example.level-up-patch"
name = "Synthetic level-up patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "lvup" }}
action = {{ kind = "list_patch", table = "kh2_level_up", source = "content/lvup.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/lvup.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2LevelUp,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_bonus_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"2: { Sora: { RewardId: 2, CharacterId: 1, HpIncrease: 10 } }";
    let manifest = format!(
        r#"format_version = 2
id = "example.bonus-patch"
name = "Synthetic bonus patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "bons" }}
action = {{ kind = "list_patch", table = "kh2_bonus", source = "content/bons.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/bons.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Bonus,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_prize_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Id: 1, BigHpOrbs: 2, Item1: 99 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.prize-patch"
name = "Synthetic prize patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "przt" }}
action = {{ kind = "list_patch", table = "kh2_prize", source = "content/przt.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/przt.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Prize,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_battle_level_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Id: 0, ProgressFlag: 4097, TwilightTown: 3 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.battle-level-patch"
name = "Synthetic battle-level patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "btlv" }}
action = {{ kind = "list_patch", table = "kh2_battle_level", source = "content/btlv.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/btlv.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2BattleLevel,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_magic_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Id: 0, Level: 1, World: 0, Command: 99 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.magic-patch"
name = "Synthetic magic patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "magc" }}
action = {{ kind = "list_patch", table = "kh2_magic", source = "content/magc.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/magc.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Magic,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_limit_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 99 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.limit-patch"
name = "Synthetic limit patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "limt" }}
action = {{ kind = "list_patch", table = "kh2_limit", source = "content/limt.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/limt.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Limit,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_voice_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Id: 26, CharacterId: 1, Priority: 1 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.voice-patch"
name = "Synthetic voice patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "vtbl" }}
action = {{ kind = "list_patch", table = "kh2_voice", source = "content/vtbl.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/vtbl.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Voice,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_enemy_params_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Id: 1, Level: 20, FireWeakness: 150 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.enemy-params-patch"
name = "Synthetic enemy parameter patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "enmp" }}
action = {{ kind = "list_patch", table = "kh2_enemy_params", source = "content/enmp.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/enmp.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2EnemyParams,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_attack_params_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Id: 10, SubId: 3, Power: 500 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.attack-params-patch"
name = "Synthetic attack parameter patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "atkp" }}
action = {{ kind = "list_patch", table = "kh2_attack_params", source = "content/atkp.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/atkp.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2AttackParams,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_sound_info_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Index: 0, Reverb: -1, Rate: 25 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.sound-info-patch"
name = "Synthetic sound-info patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "12soundinfo.bar" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "zz" }}
action = {{ kind = "list_patch", table = "kh2_sound_info", source = "content/sound.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/sound.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2SoundInfo,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_went_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"Sora:\n  0: 84\n  1: 85\n";
    let manifest = format!(
        r#"format_version = 2
id = "example.went-patch"
name = "Synthetic WENT patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "03system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "went" }}
action = {{ kind = "list_patch", table = "kh2_went", source = "content/went.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/went.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Went,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_member_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"MemberIndices:\n  - Index: 0\n    Player: 1\n    Friend1: 2\n    Friend2: 3\n    FriendWorld: 4\n";
    let manifest = format!(
        r#"format_version = 2
id = "example.member-patch"
name = "Synthetic member patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "03system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "memt" }}
action = {{ kind = "list_patch", table = "kh2_member", source = "content/member.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/member.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Member,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_area_info_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"End of Sea:\n  0:\n    Voice: 7\n";
    let manifest = format!(
        r#"format_version = 2
id = "example.area-info-patch"
name = "Synthetic area info patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "03system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "arif" }}
action = {{ kind = "list_patch", table = "kh2_area_info", source = "content/arif.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/arif.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2AreaInfo,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_place_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- Index: 0\n  MessageId: 1234\n  Padding: 0\n";
    let manifest = format!(
        r#"format_version = 2
id = "example.place-patch"
name = "Synthetic place patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "msg/us/place.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "al" }}
action = {{ kind = "list_patch", table = "kh2_place", source = "content/place.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/place.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Place,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_system_params_patch_verifies_its_nested_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"CeilingStop: 1.5\nDefenseMasterRatio: 4\n";
    let manifest = format!(
        r#"format_version = 2
id = "example.system-params-patch"
name = "Synthetic system parameter patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "03system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 1, name = "pref" }}

[variants.operations.recipe.entries.action]
kind = "transform"

[variants.operations.recipe.entries.action.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries.action.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "sstm" }}
action = {{ kind = "list_patch", table = "kh2_system_params", source = "content/sstm.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/sstm.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected outer archive recipe");
    };
    let ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
        panic!("expected nested archive recipe");
    };
    assert!(matches!(
        &nested.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2SystemParams,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_fmab_patch_verifies_its_nested_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- HighJumpHeight: 178\n  AirDodgeHeight: 86\n";
    let manifest = format!(
        r#"format_version = 2
id = "example.fmab-patch"
name = "Synthetic movement ability patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "03system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 1, name = "pref" }}

[variants.operations.recipe.entries.action]
kind = "transform"

[variants.operations.recipe.entries.action.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries.action.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "fmab" }}
action = {{ kind = "list_patch", table = "kh2_fmab", source = "content/fmab.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/fmab.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected outer archive recipe");
    };
    let ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
        panic!("expected nested archive recipe");
    };
    assert!(matches!(
        &nested.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Fmab,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_party_params_patch_verifies_its_nested_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"Sora:\n  WalkSpeed: 5.5\n";
    let manifest = format!(
        r#"format_version = 2
id = "example.party-params-patch"
name = "Synthetic party parameter patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "03system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 1, name = "pref" }}

[variants.operations.recipe.entries.action]
kind = "transform"

[variants.operations.recipe.entries.action.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries.action.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "prty" }}
action = {{ kind = "list_patch", table = "kh2_party_params", source = "content/prty.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/prty.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected outer archive recipe");
    };
    let ArchiveEntryAction::Transform(nested) = &recipe.entries[0].action else {
        panic!("expected nested archive recipe");
    };
    assert!(matches!(
        &nested.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2PartyParams,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_player_params_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { Id: 7, Character: 1, Ap: 200 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.player-params-patch"
name = "Synthetic player parameter patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "00battle.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "plrp" }}
action = {{ kind = "list_patch", table = "kh2_player_params", source = "content/plrp.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/plrp.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2PlayerParams,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_local_set_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { ProgramId: 0x1301, MapNumber: 1 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.local-set-patch"
name = "Synthetic localset patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "07localset.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "position", position = 4 }}
action = {{ kind = "list_patch", table = "kh2_local_set", source = "content/localset.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/localset.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2LocalSet,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_item_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"Items: [{ Id: 1, Name: 2 }]";
    let manifest = format!(
        r#"format_version = 2
id = "example.item-patch"
name = "Synthetic item patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "03system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "item" }}
action = {{ kind = "list_patch", table = "kh2_item", source = "content/items.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/items.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Item,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_shop_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"ProductEntryHelpers: [{ ProductIndex: 0, ItemID: 67 }]";
    let manifest = format!(
        r#"format_version = 2
id = "example.shop-patch"
name = "Synthetic shop patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "03system.bin" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "shop" }}
action = {{ kind = "list_patch", table = "kh2_shop", source = "content/shop.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/shop.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Shop,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_libretto_patch_verifies_its_declarative_payload() {
    let directory = TempDir::new().unwrap();
    let yaml = b"- { TalkMessageId: 0x1301, Type: 2, Contents: [{ CodeType: 1, Unknown: 1, TextId: 0x5501 }] }";
    let manifest = format!(
        r#"format_version = 2
id = "example.libretto-patch"
name = "Synthetic libretto patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2-pc"
games = ["kh2-final-mix"]

[[variants.operations]]
kind = "transform"
target = {{ path = "libretto-hb.bar" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 2, name = "hb" }}
action = {{ kind = "list_patch", table = "kh2_libretto", source = "content/libretto.yml", size = {}, sha256 = "{}" }}
"#,
        yaml.len(),
        digest(yaml)
    );
    let path = write_package(&directory, &manifest, &[("content/libretto.yml", yaml)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2Libretto,
            patches
        } if patches.len() == 1
    ));
}

#[test]
fn version_two_area_data_script_verifies_every_ordered_source() {
    let directory = TempDir::new().unwrap();
    let first = b"Program 1\nMapScript 3\n";
    let second = b"Program 1\nMapScript 7\n";
    let manifest = format!(
        r#"format_version = 2
id = "example.area-script"
name = "Synthetic area script"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2"
games = ["kh2-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "transform"
target = {{ path = "ard/us/hb01.ard" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 13, name = "evt" }}
action = {{ kind = "area_data_script", sources = [
  {{ source = "content/first.asm", size = {}, sha256 = "{}" }},
  {{ source = "content/second.asm", size = {}, sha256 = "{}" }}
] }}
"#,
        first.len(),
        digest(first),
        second.len(),
        digest(second)
    );
    let path = write_package(
        &directory,
        &manifest,
        &[("content/first.asm", first), ("content/second.asm", second)],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::AreaDataScript { sources } if sources.len() == 2
    ));
}

#[test]
fn version_two_synthesis_patch_verifies_every_ordered_source() {
    let directory = TempDir::new().unwrap();
    let first = b"- { Id: 1, Unlock: 2 }";
    let second = b"- { Id: 1, Unlock: 3 }";
    let manifest = format!(
        r#"format_version = 2
id = "example.synthesis-patch"
name = "Synthetic synthesis patch"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh2"
games = ["kh2-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "transform"
target = {{ path = "mixdata.bar" }}

[variants.operations.recipe]
format = "bar_v1"

[[variants.operations.recipe.entries]]
selector = {{ by = "named", kind = 45, name = "reci" }}
action = {{ kind = "synthesis_patch", format = "recipe", sources = [
  {{ source = "content/first.yml", size = {}, sha256 = "{}" }},
  {{ source = "content/second.yml", size = {}, sha256 = "{}" }}
] }}
"#,
        first.len(),
        digest(first),
        second.len(),
        digest(second)
    );
    let path = write_package(
        &directory,
        &manifest,
        &[("content/first.yml", first), ("content/second.yml", second)],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::Transform(recipe) =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected archive recipe");
    };
    assert!(matches!(
        &recipe.entries[0].action,
        ArchiveEntryAction::ListPatch {
            kind: moogle_domain::ListPatchKind::Kh2SynthesisRecipe,
            patches
        } if patches.len() == 2
            && patches[0].path.as_str() == "content/first.yml"
            && patches[1].path.as_str() == "content/second.yml"
    ));
}

#[test]
fn opens_and_verifies_a_synthetic_package_without_extraction() {
    let directory = TempDir::new().expect("create temp directory");
    let expected_digest = digest(CONTENT);
    let path = write_package(
        &directory,
        &manifest(expected_digest, CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );

    let package =
        ModPackage::open(&path, &PackageLimits::default()).expect("package should be valid");
    package.verify_all().expect("digest should match");
    assert_eq!(package.manifest().id.as_str(), "example.synthetic");

    let mut copied = Vec::new();
    package
        .copy_content_to(&first_content(package.manifest()), &mut copied)
        .expect("stream copy should succeed");
    assert_eq!(copied, CONTENT);
    assert!(!directory.path().join("content").exists());
}

#[test]
fn rejects_content_digest_mismatch_during_streaming_verification() {
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(Digest::new([0; 32]), CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );
    let package =
        ModPackage::open(&path, &PackageLimits::default()).expect("structure should be valid");

    assert!(matches!(
        package.verify_all(),
        Err(PackageError::ContentDigestMismatch { .. })
    ));
}

#[test]
fn rejects_unsafe_or_ambiguous_archive_paths() {
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(digest(CONTENT), CONTENT.len()),
        &[("content\\example.bin", CONTENT)],
    );

    assert!(matches!(
        ModPackage::open(&path, &PackageLimits::default()),
        Err(PackageError::AmbiguousSeparator(_))
    ));
}

#[test]
fn rejects_hidden_unreferenced_content() {
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(digest(CONTENT), CONTENT.len()),
        &[("content/hidden.bin", CONTENT)],
    );

    assert!(matches!(
        ModPackage::open(&path, &PackageLimits::default()),
        Err(PackageError::UndeclaredContent(_))
    ));
}

#[test]
fn rejects_case_colliding_entries() {
    let directory = TempDir::new().expect("create temp directory");
    let text = manifest(digest(CONTENT), CONTENT.len());
    let path = write_package(
        &directory,
        &text,
        &[
            ("content/example.bin", CONTENT),
            ("CONTENT/EXAMPLE.BIN", CONTENT),
        ],
    );

    assert!(matches!(
        ModPackage::open(&path, &PackageLimits::default()),
        Err(PackageError::DuplicateEntry(_))
    ));
}

#[test]
fn manifest_rejects_unknown_fields() {
    let directory = TempDir::new().expect("create temp directory");
    let mut text = manifest(digest(CONTENT), CONTENT.len());
    text.push_str("unknown = true\n");
    let path = write_package(&directory, &text, &[("content/example.bin", CONTENT)]);

    assert!(matches!(
        ModPackage::open(&path, &PackageLimits::default()),
        Err(PackageError::ManifestToml(_))
    ));
}

#[test]
fn enforces_configured_entry_limits_before_streaming() {
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(digest(CONTENT), CONTENT.len()),
        &[("content/example.bin", CONTENT)],
    );
    let limits = PackageLimits {
        max_entries: 1,
        ..PackageLimits::default()
    };

    assert!(matches!(
        ModPackage::open(&path, &limits),
        Err(PackageError::TooManyEntries { .. })
    ));
}

#[test]
fn an_almost_empty_file_is_not_mistaken_for_a_bomb() {
    // Zeros compress about as well as Deflate allows, close to 1032:1.
    let empty = vec![0_u8; 8 * 1024 * 1024];
    let directory = TempDir::new().expect("create temp directory");
    let path = write_package(
        &directory,
        &manifest(digest(&empty), empty.len()),
        &[("content/example.bin", &empty)],
    );
    assert!(std::fs::metadata(&path).unwrap().len() < empty.len() as u64 / 500);
    ModPackage::open(&path, &PackageLimits::default())
        .unwrap()
        .verify_all()
        .unwrap();

    let limits = PackageLimits {
        max_compression_ratio: 500,
        ..PackageLimits::default()
    };
    assert!(matches!(
        ModPackage::open(&path, &limits),
        Err(PackageError::CompressionRatioExceeded { .. })
    ));
}

#[test]
fn ordered_list_patch_set_is_verified_and_preserved() {
    const FIRST: &[u8] = b"0: first.mdls\n";
    const SECOND: &[u8] = b"0: second.mdls\n";
    let directory = TempDir::new().unwrap();
    let text = format!(
        r#"format_version = 2
id = "example.resources"
name = "Resource patches"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh1-pc"
games = ["kh1-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "list_patch_set"
target = {{ path = "room.ard" }}
table = "kh1_ard_resource"
sources = [
  {{ source = "content/z-first.yml", size = {}, sha256 = "{}" }},
  {{ source = "content/a-second.yml", size = {}, sha256 = "{}" }},
]
"#,
        FIRST.len(),
        digest(FIRST),
        SECOND.len(),
        digest(SECOND),
    );
    let path = write_package(
        &directory,
        &text,
        &[
            ("content/z-first.yml", FIRST),
            ("content/a-second.yml", SECOND),
        ],
    );
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
    let PatchAction::ListPatch { kind, patches } =
        package.manifest().variants[0].operations[0].action(&package.manifest().id)
    else {
        panic!("expected ordered list patch set");
    };
    assert_eq!(kind, moogle_domain::ListPatchKind::Kh1ArdResource);
    assert_eq!(patches[0].path.as_str(), "content/z-first.yml");
    assert_eq!(patches[1].path.as_str(), "content/a-second.yml");
}

#[test]
fn empty_list_patch_set_is_rejected() {
    let directory = TempDir::new().unwrap();
    let text = r#"format_version = 2
id = "example.resources"
name = "Resource patches"
version = "1.0.0"
authors = ["Moogle Workshop tests"]

[[variants]]
id = "kh1-pc"
games = ["kh1-final-mix"]
editions = ["pc-hd-1.5-2.5"]

[[variants.operations]]
kind = "list_patch_set"
target = { path = "room.ard" }
table = "kh1_ard_resource"
sources = []
"#;
    let path = write_package(&directory, text, &[]);
    assert!(matches!(
        ModPackage::open(path, &PackageLimits::default()),
        Err(PackageError::Manifest(ManifestError::EmptyListPatchSet))
    ));
}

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
    let path = write_package(&directory, &text, &[("content/extra.bin", CONTENT)]);
    let package = ModPackage::open(path, &PackageLimits::default()).unwrap();
    package.verify_all().unwrap();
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
