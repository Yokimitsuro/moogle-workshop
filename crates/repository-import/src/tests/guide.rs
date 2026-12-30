//! The examples of `docs/making-mods.md` must work.

use super::fixture::Repository;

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

#[test]
fn every_example_of_the_guide_can_be_added() {
    let recipes: Vec<_> = examples()
        .filter(|example| example.starts_with("title:"))
        .collect();
    assert_eq!(recipes.len(), 7);
    for recipe in recipes {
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
