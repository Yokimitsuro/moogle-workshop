//! The connection for the files of the releases of GitHub.

use reqwest::Url;
use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use std::time::Duration;

/// GitHub sends the files from other addresses. Only those are accepted.
pub(super) fn client(timeout: Duration) -> Result<Client, String> {
    let policy = Policy::custom(|attempt| {
        let is_known = matches!(
            attempt.url().host_str(),
            Some(
                "github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
            )
        );
        if is_known && is_plain(attempt.url()) && attempt.previous().len() <= 3 {
            attempt.follow()
        } else {
            attempt.error("Unapproved release download redirect")
        }
    });
    Client::builder()
        .user_agent("MoogleWorkshop/0.1")
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .redirect(policy)
        .build()
        .map_err(|error| error.to_string())
}

fn is_plain(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
}

/// Whether an address is on GitHub.
pub(super) fn is_github(url: &Url) -> bool {
    is_plain(url) && url.host_str() == Some("github.com")
}
