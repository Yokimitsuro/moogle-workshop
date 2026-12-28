//! Asks GitHub for repositories and small files.

use reqwest::StatusCode;
use reqwest::blocking::{Client, Response};
use serde::Deserialize;
use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;

use super::Result;

pub(super) const PAGE_SIZE: usize = 100;
const MAX_LISTING_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Deserialize)]
pub(super) struct SearchPage {
    pub(super) total_count: usize,
    #[serde(default)]
    pub(super) incomplete_results: bool,
    pub(super) items: Vec<Repository>,
}

#[derive(Deserialize)]
pub(super) struct Repository {
    pub(super) full_name: String,
    pub(super) description: Option<String>,
    #[serde(default)]
    pub(super) topics: Vec<String>,
    #[serde(default)]
    pub(super) stargazers_count: u64,
    pub(super) pushed_at: Option<String>,
}

/// Names go into addresses, so they can only have the letters that GitHub allows.
pub(super) fn checked_repository(name: &str) -> Result<&str> {
    let valid = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && part.bytes().any(|byte| byte != b'.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    name.split_once('/')
        .filter(|(owner, repository)| valid(owner) && valid(repository))
        .map(|_| name)
        .ok_or_else(|| "Invalid GitHub repository name".to_owned())
}

pub(super) fn search(topic: &str, page: usize) -> Result<SearchPage> {
    let response = get(&format!(
        "https://api.github.com/search/repositories?q=topic:{topic}&sort=stars&order=desc&per_page={PAGE_SIZE}&page={page}"
    ))?;
    let bytes = body(response, MAX_LISTING_BYTES)?;
    serde_json::from_slice(&bytes).map_err(|error| format!("Unexpected GitHub answer: {error}"))
}

pub(super) fn client() -> Result<&'static Client> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    Ok(match CLIENT.get() {
        Some(client) => client,
        None => {
            let client = Client::builder()
                .user_agent("MoogleWorkshop/0.1")
                .https_only(true)
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(30))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|error| error.to_string())?;
            CLIENT.get_or_init(|| client)
        }
    })
}

pub(super) fn get(url: &str) -> Result<Response> {
    client()?
        .get(url)
        .send()
        .map_err(|error| format!("GitHub could not be reached: {error}"))
}

pub(super) fn body(response: Response, limit: u64) -> Result<Vec<u8>> {
    match response.status() {
        StatusCode::OK => {}
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            return Err("GitHub search limit reached".into());
        }
        status => return Err(format!("GitHub answered with an error: {status}")),
    }
    let mut bytes = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("GitHub could not be reached: {error}"))?;
    if bytes.len() as u64 > limit {
        return Err("The file from GitHub is too large".into());
    }
    Ok(bytes)
}
