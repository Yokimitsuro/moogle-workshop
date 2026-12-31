//! Mods with a `mod.yml` that is not complete or has mistakes.

use moogle_domain::{AssetTarget, PatchAction};
use moogle_source_download::GitHub;
use tempfile::TempDir;
use url::Url;

use super::fixture::Repository;
use crate::error::ImportError;
use crate::manifest::parse;
use crate::review::{RepositoryReview, prepare_checkout};

const COPY: &str = "- name: a.bin\n  method: copy\n  source:\n  - name: a.bin\n";

fn review(url: &str, files: &[(&str, &str)]) -> Result<RepositoryReview, ImportError> {
    let checkout = TempDir::new().unwrap();
    for (name, text) in files {
        std::fs::write(checkout.path().join(name), text).unwrap();
    }
    let url = Url::parse(url).unwrap();
    let commit = "0123456789abcdef".into();
    prepare_checkout(checkout, url, commit, &GitHub::default(), &|_, _, _| {})
        .map(|prepared| prepared.review().clone())
}

#[test]
fn a_mod_without_a_title_has_the_name_of_its_repository() {
    for title in ["", "title: ''\n", "wtitle: Guitar\n"] {
        let recipe = format!("{title}game: kh2\nassets:\n{COPY}");
        let files = [("mod.yml", recipe.as_str()), ("a.bin", "a")];
        let title = |url| review(url, &files).unwrap().title;
        assert_eq!(
            title("https://github.com/author/Guitar-Hero.git"),
            "Guitar-Hero"
        );
        assert_eq!(title("https://archive.moogle.invalid/0123abcd"), "Mod");
    }
}

#[test]
fn an_empty_list_of_assets_before_the_good_one_is_ignored() {
    for recipe in [
        format!("title: Twice\nassets:\n\n# Old\nassets:\n{COPY}"),
        format!("title: Twice\nassets:\nassets:\n{COPY}").replace('\n', "\r"),
    ] {
        assert_eq!(parse(recipe.as_bytes()).unwrap().assets.len(), 1);
    }
    let recipe = format!("title: Twice\nassets:\n{COPY}assets:\n{COPY}");
    assert!(parse(recipe.as_bytes()).is_err());
}

#[test]
fn fields_without_a_value_do_nothing() {
    let recipe = "title: Tool\nassets:\n- name: a.bin\n  method: copy\n  multi:\n  type:\n  motionsetType: Default\n  source:\n  - name: a.bin\n    method:\n    platform:\n    package:\n    multi:\n    source:\n    required: false\n    motionsetType: Default\n    index: 0\n";
    let manifest = parse(recipe.as_bytes()).unwrap();
    assert_eq!(manifest.native_assets().unwrap().len(), 1);
    let recipe = recipe.replace("required: false", "required: true");
    let manifest = parse(recipe.as_bytes()).unwrap();
    assert!(manifest.native_assets().is_err());
}

#[test]
fn changes_without_their_files_are_left_out() {
    let recipe = format!(
        "title: Incomplete\ngame: kh2\nassets:\n{COPY}- name: b.bin\n  method: copy\n  source:\n  - name: b.bin\n- name: c.bar\n  method: binarc\n  source:\n  - name: one\n    type: model\n    method: copy\n    source:\n    - name: a.bin\n  - name: two\n    type: model\n    method: copy\n    source:\n    - name: b.bin\n"
    );
    let package = Repository::new(&recipe).file("a.bin", "a").package(None);
    let operations = &package.manifest().variants[0].operations;
    assert_eq!(operations.len(), 2);
    let PatchAction::Transform(archive) = operations[1].action(&package.manifest().id) else {
        panic!("expected an archive");
    };
    assert_eq!(archive.entries.len(), 1);

    let warning = "Faltan archivos del mod en su repositorio. Esos cambios no se incluyen.";
    let url = "https://github.com/author/mod";
    let incomplete = review(url, &[("mod.yml", &recipe), ("a.bin", "a")]).unwrap();
    assert!(incomplete.can_import);
    assert!(incomplete.warnings.iter().any(|text| text == warning));
    let complete = review(url, &[("mod.yml", &recipe), ("a.bin", "a"), ("b.bin", "b")]).unwrap();
    assert!(!complete.warnings.iter().any(|text| text == warning));

    let empty = review(url, &[("mod.yml", &recipe)]).unwrap();
    assert!(!empty.can_import);
    assert!(matches!(
        Repository::new(&recipe).import(None),
        Err(ImportError::MissingFiles)
    ));
}

#[test]
fn a_copy_uses_the_first_of_its_files() {
    let recipe = format!("title: Several\ngame: kh2\nassets:\n{COPY}  - name: b.bin\n");
    let package = Repository::new(&recipe).file("a.bin", "a").package(None);
    assert_eq!(package.manifest().variants[0].operations.len(), 1);
    let files = [("mod.yml", recipe.as_str()), ("a.bin", "a")];
    let review = review("https://github.com/author/mod", &files).unwrap();
    assert!(review.can_import);
    assert!(
        review
            .warnings
            .iter()
            .any(|text| text.contains("varios archivos"))
    );
}

#[test]
fn the_values_of_a_preference_are_options_that_replace_the_initial_one() {
    let asset = |name: &str, value: &str| {
        format!(
            "- name: crown.dds\n  method: copy\n  condition:\n    key: crown\n    value: {value}\n  source:\n  - name: {name}.dds\n"
        )
    };
    let recipe = format!(
        "title: Crowns\ngame: kh3d\npreferences:\n- title: Crown\n  key: crown\n  type: options\n  options: [None, Royal Gold]\n  value: None\nassets:\n{}{}",
        asset("gold", "Royal Gold"),
        asset("none", "none"),
    );
    let package = Repository::new(&recipe)
        .file("gold.dds", "gold")
        .file("none.dds", "none")
        .package(None);
    let manifest = package.manifest();
    assert_eq!(manifest.format_version, 6);
    let variant = &manifest.variants[0];
    assert_eq!(variant.operations.len(), 1);
    let option = &variant.optional_groups[0];
    assert_eq!(option.id, "preference-001-royal-gold");
    assert_eq!(option.only_one_of.as_deref(), Some("Crown"));
    assert_eq!(option.name, "Crown: Royal Gold");
    assert_eq!(
        option.operations[0].target(),
        variant.operations[0].target()
    );
    assert!(matches!(
        option.operations[0].target(),
        AssetTarget::Path(path) if path.as_str() == "crown.dds"
    ));

    // A preference that is only on or off is named by its title.
    let switch = recipe
        .replace("None", "No")
        .replace("none\n  source", "no\n  source")
        .replace("Royal Gold", "Yes");
    let package = Repository::new(&switch)
        .file("gold.dds", "gold")
        .file("none.dds", "none")
        .package(None);
    let option = &package.manifest().variants[0].optional_groups[0];
    assert_eq!(option.id, "preference-001-yes");
    assert_eq!(option.name, "Crown");

    let unknown = recipe.replace("key: crown\n  type", "key: wings\n  type");
    assert!(matches!(
        Repository::new(&unknown).import(None),
        Err(ImportError::Manifest(_))
    ));
}
