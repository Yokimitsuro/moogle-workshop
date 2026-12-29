//! The versions of a file for other languages. Each release of the game only has some of them,
//! and mods often change all.

const LANGUAGES: [&str; 9] = ["jp", "us", "uk", "fr", "gr", "de", "it", "sp", "fm"];

fn is_language(name: &str) -> bool {
    LANGUAGES
        .iter()
        .any(|language| name.eq_ignore_ascii_case(language))
}

/// The names that the same file can have in other releases: `ard/jp/al11.ard`,
/// `ard/us/al11.ard` and `ard/al11.ard`, or `obj/P_EX100.a.us` and `obj/P_EX100.a.fm`.
pub(crate) fn other_versions(path: &str) -> Vec<String> {
    let parts = path.split('/').collect::<Vec<_>>();
    let Some((file, folders)) = parts.split_last() else {
        return Vec::new();
    };
    if let Some((name, extension)) = file.rsplit_once('.')
        && is_language(extension)
    {
        let folder = path.strip_suffix(file).unwrap_or_default();
        return LANGUAGES
            .iter()
            .map(|language| format!("{folder}{name}.{language}"))
            .collect();
    }
    let (before, after) = match folders.iter().position(|folder| is_language(folder)) {
        Some(place) => (&parts[..place], &parts[place + 1..]),
        None if folders.is_empty() => return Vec::new(),
        None => parts.split_at(1),
    };
    let without_language = [before, after].concat().join("/");
    LANGUAGES
        .iter()
        .map(|language| [before, &[*language], after].concat().join("/"))
        .chain([without_language])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::other_versions;

    #[test]
    fn finds_the_file_of_other_languages() {
        for path in ["ard/jp/al11.ard", "ard/al11.ard"] {
            let versions = other_versions(path);
            assert!(versions.contains(&"ard/us/al11.ard".into()));
            assert!(versions.contains(&"ard/al11.ard".into()));
        }
        let versions = other_versions("obj/P_EX100.a.jp");
        assert!(versions.contains(&"obj/P_EX100.a.us".into()));
        assert!(other_versions("00battle.bin").is_empty());
    }
}
