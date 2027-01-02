//! Asks GitHub for the last release of a repository and its files.

use percent_encoding::percent_decode_str;
use reqwest::blocking::{Client, Response};
use reqwest::header::{LOCATION, RANGE};
use reqwest::redirect::Policy;
use reqwest::{StatusCode, Url};
use std::io::Read;
use std::ops::Range;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use super::{Release, ReleaseError, ReleaseFile, Releases};

const USER_AGENT: &str = "MoogleWorkshop/0.1";
/// The longest wait for the next bytes, not for the whole file.
const TIMEOUT: Duration = Duration::from_secs(60);
const MAX_RELEASE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;

/// It connects the first time that it is asked for something.
#[derive(Default)]
pub struct GitHub {
    client: OnceLock<Client>,
    /// The address of the last file, and where GitHub really has it. Without this, each part would
    /// be one more question to GitHub, which only allows some.
    place: Mutex<Option<(String, Url)>>,
}

impl GitHub {
    fn client(&self) -> Result<&Client, ReleaseError> {
        if let Some(client) = self.client.get() {
            return Ok(client);
        }
        // GitHub sends the files from other addresses. Only those are accepted.
        let policy = Policy::custom(|attempt| {
            let is_known = matches!(
                attempt.url().host_str(),
                Some(
                    "api.github.com"
                        | "github.com"
                        | "release-assets.githubusercontent.com"
                        | "objects.githubusercontent.com"
                )
            );
            if is_known && is_plain(attempt.url()) && attempt.previous().len() <= MAX_REDIRECTS {
                attempt.follow()
            } else {
                attempt.error("Unapproved release download redirect")
            }
        });
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(10))
            .timeout(TIMEOUT)
            .redirect(policy)
            .build()?;
        Ok(self.client.get_or_init(|| client))
    }

    /// A file of a release, from its address.
    pub fn get(&self, url: &str) -> Result<Response, ReleaseError> {
        self.ask(approved(url)?, None)
    }

    fn ask(&self, url: Url, part: Option<&Range<u64>>) -> Result<Response, ReleaseError> {
        let mut request = self.client()?.get(url);
        if let Some(part) = part {
            request = request.header(RANGE, format!("bytes={}-{}", part.start, part.end - 1));
        }
        let response = request.send()?.error_for_status()?;
        // Without this answer, the file starts again from its first byte.
        if part.is_some() && response.status() != StatusCode::PARTIAL_CONTENT {
            return Err(ReleaseError::Status(response.status().as_u16()));
        }
        Ok(response)
    }

    fn known_place(&self, url: &str) -> Option<Url> {
        let place = self.place.lock().unwrap_or_else(PoisonError::into_inner);
        let (_, place) = place.as_ref().filter(|(other, _)| other == url)?;
        Some(place.clone())
    }

    /// The name of the last version. Asking for it does not use up what GitHub allows without an
    /// account: the page of the last version sends to the one with its name.
    pub fn last_version(repository: &str) -> Result<Option<String>, ReleaseError> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .https_only(true)
            .timeout(Duration::from_secs(20))
            .redirect(Policy::none())
            .build()?;
        let mut page = format!("https://github.com/{repository}/releases/latest");
        for _ in 0..=MAX_REDIRECTS {
            let answer = client.head(&page).send()?.error_for_status()?;
            let next = answer.headers().get(LOCATION);
            let next = next.and_then(|next| next.to_str().ok());
            let Some(next) = next
                .and_then(|next| Url::parse(next).ok())
                .filter(is_github)
            else {
                return Ok(None);
            };
            if let Some(version) = version_in(&next) {
                return Ok(Some(version));
            }
            // The repository can have another name now.
            if !next.path().ends_with("/releases/latest") {
                return Ok(None);
            }
            page = next.into();
        }
        Ok(None)
    }
}

impl Releases for GitHub {
    fn last(&self, repository: &str) -> Result<Release, ReleaseError> {
        let url = format!("https://api.github.com/repos/{repository}/releases/latest");
        let answer = self.client()?.get(url).send()?;
        match answer.status() {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND => return Err(ReleaseError::NoVersion),
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
                return Err(ReleaseError::Limit);
            }
            status => return Err(ReleaseError::Status(status.as_u16())),
        }
        let mut json = Vec::new();
        answer
            .take(MAX_RELEASE_BYTES + 1)
            .read_to_end(&mut json)
            .map_err(|error| ReleaseError::Unreachable(error.to_string()))?;
        if json.len() as u64 > MAX_RELEASE_BYTES {
            return Err(ReleaseError::Answer("too large".into()));
        }
        Release::read(&json)
    }

    fn open(&self, file: &ReleaseFile, part: Range<u64>) -> Result<Box<dyn Read>, ReleaseError> {
        let part = Some(&part).filter(|part| **part != (0..file.size));
        // That place only works for some minutes.
        if let Some(place) = self.known_place(&file.url)
            && let Ok(answer) = self.ask(place, part)
        {
            return Ok(Box::new(answer));
        }
        let answer = self.ask(approved(&file.url)?, part)?;
        let place = (file.url.clone(), answer.url().clone());
        *self.place.lock().unwrap_or_else(PoisonError::into_inner) = Some(place);
        Ok(Box::new(answer))
    }
}

/// The files are only asked from GitHub.
fn approved(url: &str) -> Result<Url, ReleaseError> {
    let url = Url::parse(url).ok().filter(is_github);
    url.ok_or_else(|| ReleaseError::Answer("unapproved download address".into()))
}

fn is_plain(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
}

/// Whether an address is on GitHub.
#[must_use]
pub fn is_github(url: &Url) -> bool {
    is_plain(url) && url.host_str() == Some("github.com")
}

/// The `owner/name` of a repository on GitHub.
#[must_use]
pub fn repository_name(url: &str) -> Option<String> {
    let url = Url::parse(url).ok().filter(is_github)?;
    let path = url.path().trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    let is_name = |part: &str| {
        part.bytes().any(|byte| byte != b'.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    (is_name(owner) && is_name(name)).then(|| path.to_owned())
}

fn version_in(page: &Url) -> Option<String> {
    let (_, version) = page.path().split_once("/releases/tag/")?;
    let version = percent_decode_str(version).decode_utf8().ok()?;
    Some(version.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_of_a_release_has_its_version() {
        let version = |end: &str| {
            let page = format!("https://github.com/Aqua/Editor/{end}");
            version_in(&Url::parse(&page).unwrap())
        };
        assert_eq!(version("releases/tag/v1.2").as_deref(), Some("v1.2"));
        assert_eq!(
            version("releases/tag/editor%2Fv1%2B2").as_deref(),
            Some("editor/v1+2")
        );
        // Without releases, it goes to the list.
        assert_eq!(version("releases"), None);
    }

    #[test]
    fn only_the_repositories_of_github_have_a_name() {
        for url in [
            "https://github.com/Aqua/Voices",
            "https://github.com/Aqua/Voices/",
            "https://github.com/Aqua/Voices.git",
        ] {
            assert_eq!(repository_name(url).as_deref(), Some("Aqua/Voices"));
        }
        for url in [
            "http://github.com/Aqua/Voices",
            "https://user@github.com/Aqua/Voices",
            "https://codeberg.org/Aqua/Voices",
            "https://github.com/Aqua",
            "https://github.com/Aqua/..",
            "https://github.com/Aqua/Voices/releases",
            "https://github.com/Aqua/Voi%20ces",
        ] {
            assert_eq!(repository_name(url), None, "{url}");
        }
    }

    #[test]
    fn a_file_cannot_come_from_another_place() {
        let github = GitHub::default();
        for url in [
            "http://github.com/Aqua/Voices/releases/download/v1/a.zip",
            "https://example.com/Aqua/Voices/releases/download/v1/a.zip",
            "https://user@github.com/Aqua/Voices/releases/download/v1/a.zip",
        ] {
            assert!(
                matches!(github.get(url), Err(ReleaseError::Answer(_))),
                "{url}"
            );
        }
    }
}
