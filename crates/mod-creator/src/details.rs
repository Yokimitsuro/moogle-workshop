//! What the person writes about the mod.

use moogle_repository_import::NeededMod;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::error::{Error, Result};

const MAX_NAME: usize = 256;
const MAX_DESCRIPTION: usize = 16_384;
const MAX_ID_NAME: usize = 40;
const MAX_GROUP_NAME: usize = 60;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModDetails {
    pub name: String,
    pub author: String,
    /// `1` and `1.2` are also valid.
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: Option<PathBuf>,
    /// The group of each option that has one, by the name of the option. The player turns on only
    /// one of the same group.
    #[serde(default)]
    pub groups: BTreeMap<String, String>,
    /// The other mods that it needs: their address in GitHub, or `owner/repository`.
    #[serde(default)]
    pub needs: Vec<String>,
}

/// The same, already checked.
pub(crate) struct About {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) author: String,
    pub(crate) description: Option<String>,
    pub(crate) groups: BTreeMap<String, String>,
    pub(crate) needs: Vec<NeededMod>,
}

impl ModDetails {
    pub(crate) fn check(&self, game: &str) -> Result<About> {
        let name = self.name.trim();
        let author = self.author.trim();
        let is_valid = |text: &str| !text.is_empty() && text.len() <= MAX_NAME;
        if !is_valid(name) || !is_valid(author) {
            return Err(Error::MissingText);
        }
        let description = self.description.trim();
        if description.len() > MAX_DESCRIPTION {
            return Err(Error::TooLarge);
        }
        Ok(About {
            id: mod_id(name, author, game),
            name: name.to_owned(),
            author: author.to_owned(),
            description: (!description.is_empty()).then(|| description.to_owned()),
            groups: self.groups()?,
            needs: self.needs(game)?,
        })
    }

    /// Two groups that only differ in capital letters are the same one.
    fn groups(&self) -> Result<BTreeMap<String, String>> {
        let mut names = BTreeMap::new();
        let mut groups = BTreeMap::new();
        for (option, group) in &self.groups {
            let group = group.trim();
            if group.is_empty() {
                continue;
            }
            if group.chars().count() > MAX_GROUP_NAME || group.chars().any(char::is_control) {
                return Err(Error::GroupName(group.to_owned()));
            }
            let name = names.entry(group.to_lowercase());
            let name: &String = name.or_insert_with(|| group.to_owned());
            groups.insert(option.clone(), name.clone());
        }
        Ok(groups)
    }

    fn needs(&self, game: &str) -> Result<Vec<NeededMod>> {
        let mut needs = Vec::<NeededMod>::new();
        for text in &self.needs {
            let found = NeededMod::find(text, game);
            let found = found.ok_or_else(|| Error::NeededMod(text.clone()))?;
            if needs.iter().all(|other| other.id != found.id) {
                needs.push(found);
            }
        }
        Ok(needs)
    }
}

/// The same author, name and game are always the same mod, so a new version takes the place of
/// the old one.
fn mod_id(name: &str, author: &str, game: &str) -> String {
    let readable = match readable(name) {
        name if name.is_empty() => "mod".to_owned(),
        name => name,
    };
    let everything = format!("{}\n{}\n{game}", author.to_lowercase(), name.to_lowercase());
    let digest = format!("{:x}", Sha256::digest(everything.as_bytes()));
    format!("created.{readable}.{}", &digest[..12])
}

/// The letters and numbers of a name that an identifier can have.
pub(crate) fn readable(name: &str) -> String {
    let mut readable = String::new();
    for letter in name.to_lowercase().chars() {
        if readable.len() == MAX_ID_NAME {
            break;
        }
        if letter.is_ascii_alphanumeric() {
            readable.push(letter);
        } else if !readable.is_empty() && !readable.ends_with('-') {
            readable.push('-');
        }
    }
    readable.trim_end_matches('-').to_owned()
}

/// Accepts `v1` and `1.2`, which are not complete.
pub(crate) fn version(text: &str) -> Option<Version> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let numbers = text.split('.').map(|number| number.parse().ok());
    match numbers.collect::<Option<Vec<u64>>>().as_deref() {
        Some([major]) => Some(Version::new(*major, 0, 0)),
        Some([major, minor]) => Some(Version::new(*major, *minor, 0)),
        Some([major, minor, patch]) => Some(Version::new(*major, *minor, *patch)),
        _ => Version::parse(text).ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_versions_are_completed() {
        for (text, expected) in [
            ("1", Some("1.0.0")),
            (" v1.2 ", Some("1.2.0")),
            ("1.2.3", Some("1.2.3")),
            ("2.0.0-beta.1", Some("2.0.0-beta.1")),
            ("", None),
            ("new", None),
            ("1.2.3.4", None),
        ] {
            let found = version(text).map(|version| version.to_string());
            assert_eq!(found.as_deref(), expected, "{text}");
        }
    }

    #[test]
    fn the_same_mod_keeps_its_identifier() {
        let id = mod_id("Ventus: Días", "Ana", "kh-coded");
        assert!(id.starts_with("created.ventus-d-as."), "{id}");
        assert_eq!(id, mod_id("ventus: días", "ANA", "kh-coded"));
        assert_ne!(id, mod_id("Ventus: Días", "Eva", "kh-coded"));
        assert_ne!(id, mod_id("Ventus: Días", "Ana", "kh3-remind"));
        assert!(mod_id("ロクサス", "a", "kh3-remind").starts_with("created.mod."));
    }
}
