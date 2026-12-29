//! Downloads from a Git repository only what is asked.

use reqwest::Url;
use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use std::io::{BufReader, Read, Write};

use crate::client::{DOWNLOAD_TIMEOUT, USER_AGENT, client_of};
use crate::error::DownloadError;
use crate::repository::{ask, read_head, read_line, repository_of, same_server};
use crate::review::review_server;

/// The last version of a public repository.
pub struct LastVersion {
    server: Client,
    repository: Url,
    commit: String,
}

impl LastVersion {
    pub fn find(repository: &str) -> Result<Self, DownloadError> {
        let url = review_server(repository)?;
        let server = client_of(&url, Policy::custom(same_server), DOWNLOAD_TIMEOUT)?;
        let answer = ask(&server, &url).ok_or(DownloadError::UnexpectedAnswer)?;
        // The repository can have a new address.
        let repository = repository_of(answer.url()).ok_or(DownloadError::UnexpectedAnswer)?;
        let commit = read_head(answer).ok_or(DownloadError::UnexpectedAnswer)?;
        Ok(Self {
            server,
            repository,
            commit,
        })
    }

    pub fn commit(&self) -> &str {
        &self.commit
    }

    /// Writes a Git pack with the commit and the names of its files, but not their contents.
    pub fn download_names(&self, output: &mut dyn Write) -> Result<(), DownloadError> {
        let commit = format!("want {}", self.commit);
        self.download(&[&commit, "deepen 1", "filter blob:none"], output)
    }

    /// Writes a Git pack with the contents of some files.
    pub fn download_files(
        &self,
        ids: &[String],
        output: &mut dyn Write,
    ) -> Result<(), DownloadError> {
        let files: Vec<_> = ids.iter().map(|id| format!("want {id}")).collect();
        let files: Vec<_> = files.iter().map(String::as_str).collect();
        self.download(&files, output)
    }

    fn download(&self, what: &[&str], output: &mut dyn Write) -> Result<(), DownloadError> {
        let mut url = self.repository.clone();
        url.set_path(&format!("{}/git-upload-pack", self.repository.path()));
        let answer = self
            .server
            .post(url)
            .header("User-Agent", USER_AGENT)
            .header("Git-Protocol", "version=2")
            .header("Content-Type", "application/x-git-upload-pack-request")
            .header("Accept", "application/x-git-upload-pack-result")
            .body(question(what))
            .send()?;
        if !answer.status().is_success() {
            return Err(DownloadError::HttpStatus(answer.status().as_u16()));
        }
        read_pack(BufReader::new(answer), output)
    }
}

pub(crate) fn question(what: &[&str]) -> String {
    let agent = format!("agent={USER_AGENT}");
    let mut text = String::new();
    for text_line in ["command=fetch", &agent] {
        text.push_str(&line(text_line));
    }
    text.push_str("0001");
    for text_line in ["no-progress", "ofs-delta"].iter().chain(what) {
        text.push_str(&line(text_line));
    }
    text + &line("done") + "0000"
}

/// A line starts with its length, which also counts these four digits and the end of the line.
fn line(text: &str) -> String {
    format!("{:04x}{text}\n", text.len() + 5)
}

/// The pack is the last part of the answer. Each of its lines starts with its kind: 1 is the
/// pack, 2 is a message, and 3 is an error.
pub(crate) fn read_pack(
    mut answer: impl Read,
    output: &mut dyn Write,
) -> Result<(), DownloadError> {
    let mut next = || read_line(&mut answer).ok_or(DownloadError::UnexpectedAnswer);
    while next()?.trim_ascii_end() != b"packfile" {}
    loop {
        match next()?.split_first() {
            None => return Ok(()),
            Some((1, bytes)) => output.write_all(bytes)?,
            Some((2, _)) => (),
            Some(_) => return Err(DownloadError::UnexpectedAnswer),
        }
    }
}
