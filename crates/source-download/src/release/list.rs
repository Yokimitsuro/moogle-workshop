//! What GitHub says of the last version of a repository.

use serde::{Deserialize, Serialize};

use super::ReleaseError;
use super::github::repository_name;

pub const MAX_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_VERSION: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    files: Vec<ReleaseFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFile {
    pub name: String,
    /// The name that the page shows, when it is another one.
    pub label: Option<String>,
    pub size: u64,
    /// The old files do not have it.
    pub sha256: Option<String>,
    pub url: String,
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    /// The page of the version.
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    label: Option<String>,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

impl Release {
    pub fn read(json: &[u8]) -> Result<Self, ReleaseError> {
        let answer: Answer = serde_json::from_slice(json)
            .map_err(|error| ReleaseError::Answer(error.to_string()))?;
        if answer.tag_name.is_empty() || answer.tag_name.len() > MAX_VERSION {
            return Err(ReleaseError::Answer("invalid version".into()));
        }
        let repository = answer
            .html_url
            .split_once("/releases/")
            .and_then(|(repository, _)| repository_name(repository))
            .ok_or_else(|| ReleaseError::Answer("invalid address".into()))?;
        // All the files must be of the same repository.
        let place = format!("https://github.com/{repository}/releases/download/").to_lowercase();
        let is_there = |asset: &Asset| {
            let url = asset.browser_download_url.to_lowercase();
            url.starts_with(&place) && !url.contains("/../")
        };
        let assets = answer.assets.into_iter().filter(is_there);
        let files = assets.map(|asset| ReleaseFile {
            name: asset.name,
            label: asset.label,
            size: asset.size,
            sha256: asset
                .digest
                .and_then(|digest| Some(digest.strip_prefix("sha256:")?.to_ascii_lowercase())),
            url: asset.browser_download_url,
        });
        Ok(Self {
            version: answer.tag_name,
            files: files.collect(),
        })
    }

    /// The only file with a name like `pattern`.
    pub fn file(&self, pattern: &str) -> Result<&ReleaseFile, ReleaseError> {
        match self.files(pattern)?.as_slice() {
            [file] => Ok(file),
            _ => Err(ReleaseError::SeveralFiles(pattern.to_owned())),
        }
    }

    /// All the files with a name like `pattern`. There is at least one.
    pub fn files(&self, pattern: &str) -> Result<Vec<&ReleaseFile>, ReleaseError> {
        let found = self.files.iter().filter(|file| file.is_called(pattern));
        let found: Vec<_> = found.collect();
        if found.is_empty() {
            return Err(ReleaseError::MissingFile(pattern.to_owned()));
        }
        for file in &found {
            file.check()?;
        }
        Ok(found)
    }

    /// Everything that was published, also what cannot be downloaded.
    #[must_use]
    pub fn all_files(&self) -> &[ReleaseFile] {
        &self.files
    }
}

impl ReleaseFile {
    /// Whether it can be downloaded.
    pub fn check(&self) -> Result<(), ReleaseError> {
        if !moogle_domain::is_portable_name(&self.name) {
            return Err(ReleaseError::UnsafeName(self.name.clone()));
        }
        if self.size == 0 || self.size > MAX_DOWNLOAD_BYTES {
            return Err(ReleaseError::TooLarge);
        }
        Ok(())
    }

    fn is_called(&self, pattern: &str) -> bool {
        let mut names = [Some(&self.name), self.label.as_ref()]
            .into_iter()
            .flatten();
        names.any(|name| is_like(name, pattern))
    }
}

/// `*` is any text. Capital letters do not matter, and GitHub changes the spaces to dots.
fn is_like(name: &str, pattern: &str) -> bool {
    let [name, pattern] = [name, pattern].map(|text| text.to_lowercase().replace(' ', "."));
    let parts: Vec<_> = pattern.split('*').collect();
    let [first, middle @ .., last] = parts.as_slice() else {
        return name == pattern;
    };
    let Some(mut rest) = name
        .strip_prefix(first)
        .and_then(|rest| rest.strip_suffix(last))
    else {
        return false;
    };
    middle.iter().all(|part| {
        let found = rest.find(part);
        rest = found.map_or(rest, |place| &rest[place + part.len()..]);
        found.is_some()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_finds_the_file_of_any_version() {
        for (name, pattern) in [
            ("Editor-1.2.zip", "Editor-*.zip"),
            ("editor-1.2.ZIP", "Editor-*.zip"),
            ("Editor.zip", "Editor.zip"),
            ("Editor-win-1.2-x64.zip", "*win*x64.zip"),
            ("Editor-.zip", "Editor-*.zip"),
            ("BBS.Model.Editor.exe", "BBS Model Editor.exe"),
            ("BBS.Model.Editor.1.2.exe", "BBS Model Editor *.exe"),
        ] {
            assert!(is_like(name, pattern), "{name} {pattern}");
        }
        for (name, pattern) in [
            ("Editor.zip", "Editor-*.zip"),
            ("Editor-1.2.zip.sha256", "Editor-*.zip"),
            ("Editor-x64-win.zip", "*win*x64.zip"),
            ("ab", "ab*b"),
        ] {
            assert!(!is_like(name, pattern), "{name} {pattern}");
        }
    }

    #[test]
    fn only_one_file_can_match() {
        let release = Release::read(
            br#"{"tag_name":"v1.2","html_url":"https://github.com/Aqua/Tool/releases/tag/v1.2","other":1,"assets":[
                {"name":"Tool-win.zip","size":10,"digest":"sha256:AB","browser_download_url":"https://github.com/Aqua/Tool/releases/download/v1.2/a"},
                {"name":"Tool-linux.zip","size":10,"digest":null,"browser_download_url":"https://github.com/aqua/tool/releases/download/v1.2/b"},
                {"name":"Tool.x64.exe","label":"Tool (x64).exe","size":10,"digest":null,"browser_download_url":"https://github.com/Aqua/Tool/releases/download/v1.2/d"},
                {"name":"Stolen.zip","size":10,"digest":null,"browser_download_url":"https://github.com/Riku/Tool/releases/download/v1.2/e"},
                {"name":"Escaped.zip","size":10,"digest":null,"browser_download_url":"https://github.com/Aqua/Tool/releases/download/../../../../Riku/f"},
                {"name":"Outside.zip","size":10,"digest":null,"browser_download_url":"https://example.com/Aqua/Tool/releases/download/v1.2/g"},
                {"name":"Huge.zip","size":99999999999,"digest":null,"browser_download_url":"https://github.com/Aqua/Tool/releases/download/v1.2/c"}]}"#,
        )
        .unwrap();
        assert_eq!(release.version, "v1.2");
        assert_eq!(
            release.file("*win.zip").unwrap().sha256.as_deref(),
            Some("ab")
        );
        assert!(release.file("Tool-LINUX.zip").unwrap().sha256.is_none());
        for name in ["Tool (x64).exe", "Tool.x64.exe", "Tool*.exe"] {
            assert_eq!(release.file(name).unwrap().name, "Tool.x64.exe", "{name}");
        }
        assert_eq!(release.files("Tool-*.zip").unwrap().len(), 2);
        let error = |pattern| release.file(pattern).unwrap_err();
        assert!(matches!(error("Tool-*.zip"), ReleaseError::SeveralFiles(_)));
        for name in ["Other.zip", "Stolen.zip", "Escaped.zip", "Outside.zip"] {
            assert!(
                matches!(error(name), ReleaseError::MissingFile(_)),
                "{name}"
            );
        }
        assert!(matches!(error("Huge.zip"), ReleaseError::TooLarge));
        assert!(Release::read(br#"{"message":"Not Found"}"#).is_err());
    }
}
