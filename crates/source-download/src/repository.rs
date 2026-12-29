//! Asks Git repositories for their last version and their address. Nothing is downloaded: the start of the answer
//! already says it.

use reqwest::Url;
use reqwest::blocking::{Client, Response};
use reqwest::redirect::{Action, Attempt, Policy};
use std::collections::BTreeMap;
use std::io::Read;
use std::time::Duration;

use crate::client::{USER_AGENT, client_of};
use crate::review::review_server;

const AT_ONCE: usize = 8;
const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_REDIRECTS: usize = 3;
const QUESTION: &str = "/info/refs";

/// The last commit of each repository, in the same order. It is `None` when it cannot be known,
/// for example without internet.
pub fn latest_commits(repositories: &[String]) -> Vec<Option<String>> {
    let urls: Vec<_> = repositories
        .iter()
        .map(|repository| review_server(repository).ok())
        .collect();
    let mut servers = BTreeMap::new();
    for url in urls.iter().flatten() {
        servers
            .entry(url.host_str())
            .or_insert_with(|| client_of(url, Policy::custom(same_server), TIMEOUT).ok());
    }
    let ask = |url: &Url| latest_commit(servers.get(&url.host_str())?.as_ref()?, url);

    let mut commits = vec![None; urls.len()];
    std::thread::scope(|scope| {
        let ask = &ask;
        for (urls, commits) in split(&urls, &mut commits) {
            scope.spawn(move || {
                for (url, commit) in urls.iter().zip(commits) {
                    *commit = url.as_ref().and_then(ask);
                }
            });
        }
    });
    commits
}

/// The work of each thread.
fn split<'a, A, B>(
    questions: &'a [A],
    answers: &'a mut [B],
) -> impl Iterator<Item = (&'a [A], &'a mut [B])> {
    let size = questions.len().div_ceil(AT_ONCE).max(1);
    questions.chunks(size).zip(answers.chunks_mut(size))
}

/// A repository that changed its name sends to the new one, in the same server.
pub(crate) fn same_server(attempt: Attempt<'_>) -> Action {
    let first = attempt.previous().first();
    let is_same = first.is_some_and(|first| first.origin() == attempt.url().origin());
    if is_same && attempt.previous().len() <= MAX_REDIRECTS {
        attempt.follow()
    } else {
        attempt.stop()
    }
}

/// The new address of a repository that changed its name, or `None` when it is still the same.
pub fn new_address(repository: &str) -> Option<String> {
    let url = review_server(repository).ok()?;
    let server = client_of(&url, Policy::custom(same_server), TIMEOUT).ok()?;
    let address = repository_of(ask(&server, &url)?.url())?;
    (address != url).then(|| address.into())
}

/// The repository that gave an answer.
pub(crate) fn repository_of(answer: &Url) -> Option<Url> {
    let mut url = answer.clone();
    url.set_path(answer.path().strip_suffix(QUESTION)?);
    url.set_query(None);
    Some(url)
}

fn latest_commit(server: &Client, repository: &Url) -> Option<String> {
    read_head(ask(server, repository)?)
}

pub(crate) fn ask(server: &Client, repository: &Url) -> Option<Response> {
    let mut url = repository.clone();
    let path = repository.path().trim_end_matches('/');
    url.set_path(&format!("{path}{QUESTION}"));
    url.set_query(Some("service=git-upload-pack"));
    let response = server
        .get(url)
        .header("User-Agent", USER_AGENT)
        .send()
        .ok()?;
    response.status().is_success().then_some(response)
}

/// The answer starts with the name of the service, an empty line, and the commit of `HEAD`.
pub(crate) fn read_head(mut answer: impl Read) -> Option<String> {
    if read_line(&mut answer)?.trim_ascii_end() != b"# service=git-upload-pack"
        || !read_line(&mut answer)?.is_empty()
    {
        return None;
    }
    let line = read_line(&mut answer)?;
    let (commit, name) = line.split_at_checked(line.iter().position(|byte| *byte == b' ')?)?;
    let is_commit = [40, 64].contains(&commit.len())
        && commit.iter().all(|byte| byte.is_ascii_hexdigit())
        && commit.iter().any(|byte| *byte != b'0');
    if !is_commit || !name.starts_with(b" HEAD\0") {
        return None;
    }
    String::from_utf8(commit.to_ascii_lowercase()).ok()
}

/// Each line starts with its length, in four hexadecimal digits that also count. The smallest
/// ones separate the parts of the answer, and give an empty line.
pub(crate) fn read_line(answer: &mut impl Read) -> Option<Vec<u8>> {
    let mut length = [0; 4];
    answer.read_exact(&mut length).ok()?;
    let length = usize::from_str_radix(std::str::from_utf8(&length).ok()?, 16).ok()?;
    let mut line = vec![0; length.saturating_sub(4)];
    answer.read_exact(&mut line).ok()?;
    Some(line)
}
