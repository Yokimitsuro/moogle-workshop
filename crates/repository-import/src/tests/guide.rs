//! The examples of `docs/making-mods.md` must work.

use super::fixture::Repository;
use super::releases::{Mod, zip};

const GUIDE: &str = include_str!("../../../../docs/making-mods.md");

fn examples() -> impl Iterator<Item = &'static str> {
    let blocks = GUIDE.split("```yaml").skip(1);
    blocks.map(|block| block.split_once("```").unwrap().0.trim_start())
}

/// A file that the guide shows. Its first line is the name.
fn shown(name: &str) -> Option<&'static str> {
    examples().find(|example| {
        let title = example.lines().next().and_then(|it| it.strip_prefix("# "));
        title == Some(name)
    })
}

/// The files of these examples are in a release.
fn with_release(recipe: &str) {
    let words = recipe.split_whitespace();
    let mut example = Mod::new(recipe);
    for name in words.filter(|word| word.ends_with(".pak") || word.ends_with(".zip")) {
        let contents = if name.ends_with(".pak") {
            b"pak".to_vec()
        } else {
            let video = format!("CriMovie/main/{name}.usm").replace('*', "1");
            zip(&[
                (&video, b"video"),
                ("mod.ini", b"name=Roxas"),
                ("Sead/a.bytes", b"song"),
                ("obj/P_EX100.mdlx", b"model"),
                ("KH1Movie/OPN.mp4", b"opening"),
            ])
        };
        example = example.publish(&name.replace('*', "1"), &contents);
    }
    let package = example.package();
    let variant = &package.manifest().variants[0];
    let options = recipe.matches("option:").count();
    assert_eq!(variant.optional_groups.len(), options, "{recipe}");
    assert!(options > 0 || !variant.operations.is_empty(), "{recipe}");
}

#[test]
fn every_example_of_the_guide_can_be_added() {
    let recipes: Vec<_> = examples()
        .filter(|example| example.starts_with("title:"))
        .collect();
    assert_eq!(recipes.len(), 13);
    for recipe in recipes {
        if recipe.contains("\ndownload:") {
            with_release(recipe);
            continue;
        }
        let names = recipe
            .lines()
            .filter_map(|line| line.trim_start().strip_prefix("- name: "));
        let files = names.filter(|name| name.contains('.'));
        let repository = files.fold(Repository::new(recipe), |repository, name| {
            repository.file(name, shown(name).unwrap_or("function _OnFrame() end"))
        });
        let package = repository.package(None);
        let variant = &package.manifest().variants[0];
        assert!(!variant.operations.is_empty(), "{recipe}");
    }
}
