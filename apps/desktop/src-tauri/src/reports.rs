//! Sends what the player writes in the form to report a problem. The website turns it into an issue
//! of GitHub, so the player needs no account.

use reqwest::StatusCode;
use reqwest::blocking::Response;
use reqwest::header::CONTENT_TYPE;
use serde::{Deserialize, Serialize};
use std::io::Read as _;
use std::time::Duration;

const ADDRESS: &str = "https://moogleworkshop.com/api/report";
const ISSUES: &str = "https://github.com/Yokimitsuro/moogle-workshop/issues/";
/// The pictures can take a while with a slow connection.
const LONGEST: Duration = Duration::from_secs(120);

/// Everything that is sent. The player has seen it.
#[derive(Serialize, Deserialize)]
pub(crate) struct Report {
    /// The same one when it is sent again, so that there is only one issue.
    id: String,
    text: String,
    game: Option<String>,
    version: String,
    system: String,
    language: String,
    /// JPEG, in base64.
    pictures: Vec<String>,
}

#[derive(Deserialize)]
struct Answer {
    url: String,
}

/// Returns the page of the new issue.
#[tauri::command]
pub(crate) async fn send_report(report: Report) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || send(&report))
        .await
        .map_err(|error| error.to_string())?
}

fn send(report: &Report) -> Result<String, String> {
    let body = serde_json::to_vec(report).map_err(|error| error.to_string())?;
    let request = crate::github::client()?.post(ADDRESS);
    let request = request.header(CONTENT_TYPE, "application/json").body(body);
    let answer = request.timeout(LONGEST).send();
    let answer = answer.map_err(|error| format!("The report could not be sent: {error}"))?;
    read(answer)
}

fn read(answer: Response) -> Result<String, String> {
    let status = answer.status();
    if status != StatusCode::CREATED {
        return Err(format!("The report was not accepted: {status}"));
    }
    let mut text = Vec::new();
    let read = answer.take(4096).read_to_end(&mut text);
    read.map_err(|error| error.to_string())?;
    issue_page(&text).ok_or_else(|| "The answer to the report is not an issue".to_owned())
}

/// The interface shows it as a link, so it can only be an issue of this project.
fn issue_page(answer: &[u8]) -> Option<String> {
    let Answer { url } = serde_json::from_slice(answer).ok()?;
    let number = url.strip_prefix(ISSUES)?;
    let is_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_issue_of_this_project_is_shown() {
        let page = |url: &str| issue_page(format!(r#"{{"url":"{url}"}}"#).as_bytes());
        let right = "https://github.com/Yokimitsuro/moogle-workshop/issues/12";
        assert_eq!(page(right).as_deref(), Some(right));
        for wrong in [
            "https://github.com/Yokimitsuro/moogle-workshop/issues/",
            "https://github.com/Yokimitsuro/moogle-workshop/issues/12?a=b",
            "https://github.com/someone/moogle-workshop/issues/12",
            "file:///12",
        ] {
            assert_eq!(page(wrong), None, "{wrong}");
        }
        assert_eq!(issue_page(b"<html>"), None);
    }
}
