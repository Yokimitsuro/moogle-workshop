//! Where a mod comes from. The importer writes it at the end of the description of the mod.

use moogle_library::PackageRecord;
use moogle_mod_package::{ModPackage, PackageLimits};
use tauri::Url;

/// The mods that came as a file have an address of this server, which does not exist.
const FILES_HOST: &str = "archive.moogle.invalid";

/// The repository of a mod, and the commit that was downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Origin {
    pub(crate) url: String,
    pub(crate) commit: String,
    pub(crate) game: String,
}

/// Every version of a mod of a repository is `0.0.0+git.` and the start of its commit.
pub(crate) fn is_from_repository(record: &PackageRecord) -> bool {
    record.key.version.build.starts_with("git.")
}

/// The repository of a mod of the library. The mods that came as a file have none.
pub(crate) fn origin_of(record: &PackageRecord) -> Option<Origin> {
    if !is_from_repository(record) {
        return None;
    }
    let package = ModPackage::open(&record.path, &PackageLimits::default()).ok()?;
    split_origin(package.manifest().description.as_deref()?).1
}

/// The text of the author and the origin. Only the exact line of the importer counts, so a
/// description that looks similar stays as it is.
pub(crate) fn split_origin(description: &str) -> (&str, Option<Origin>) {
    match read_origin(description) {
        Some((text, origin)) => {
            let is_file =
                Url::parse(&origin.url).is_ok_and(|url| url.host_str() == Some(FILES_HOST));
            (text, (!is_file).then_some(origin))
        }
        None => (description, None),
    }
}

fn read_origin(description: &str) -> Option<(&str, Origin)> {
    let (text, line) = description.rsplit_once("\nOrigen: ")?;
    let (source, rest) = line.split_once(" @ ")?;
    let (commit, game) = rest.split_once(". Juego ")?;
    if ![40, 64].contains(&commit.len()) || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let game = game
        .strip_suffix(" (declarado en mod.yml).")
        .or_else(|| game.strip_suffix(" (seleccionado por el usuario)."))?;
    if game.is_empty()
        || !game
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.')
    {
        return None;
    }
    if source.len() > 2048 || source.chars().any(char::is_control) {
        return None;
    }
    let url = Url::parse(source).ok()?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let origin = Origin {
        url: url.to_string(),
        commit: commit.to_owned(),
        game: game.to_owned(),
    };
    Some((text.trim_end(), origin))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attributed(url: &str) -> String {
        format!(
            "Author description\nOrigen: {url} @ {}. Juego kh1-final-mix (declarado en mod.yml).",
            "a".repeat(40)
        )
    }

    #[test]
    fn separates_the_origin_without_changing_the_text_of_the_author() {
        for url in [
            "https://github.com/author/mod",
            "https://codeberg.org/author/mod",
            "https://git.example/group/subgroup/mod.git",
        ] {
            let text = attributed(url);
            let (body, origin) = split_origin(&text);
            let expected = Origin {
                url: url.to_owned(),
                commit: "a".repeat(40),
                game: "kh1-final-mix".to_owned(),
            };
            assert_eq!((body, origin), ("Author description", Some(expected)));
        }
        let chosen = attributed("https://git.example/mod")
            .replace("declarado en mod.yml", "seleccionado por el usuario");
        assert!(split_origin(&chosen).1.is_some());
    }

    #[test]
    fn a_mod_that_came_as_a_file_has_no_repository() {
        let text = attributed(&format!("https://{FILES_HOST}/{}", "b".repeat(64)));
        assert_eq!(split_origin(&text), ("Author description", None));
    }

    #[test]
    fn unrecognized_or_unsafe_origins_stay_as_plain_text() {
        for url in [
            "file:///C:/tool.exe",
            "javascript:alert(1)",
            "https://user:secret@example.com/mod",
            "https://example.com/mod?token=secret",
            "https://example.com/mod#section",
        ] {
            let text = attributed(url);
            assert_eq!(split_origin(&text), (text.as_str(), None));
        }
        for text in [
            "Author description\nOrigen: not an importer footer",
            "https://example.com/mod",
            "Just a description",
        ] {
            assert_eq!(split_origin(text), (text, None));
        }
        let invalid_commit =
            attributed("https://example.com/mod").replace(&"a".repeat(40), "not-a-commit");
        assert_eq!(
            split_origin(&invalid_commit),
            (invalid_commit.as_str(), None)
        );
    }
}
