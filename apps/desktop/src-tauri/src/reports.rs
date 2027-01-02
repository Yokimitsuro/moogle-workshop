//! Sends what the player writes in the form to report a problem. The website turns it into an issue
//! of GitHub, so the player needs no account.

use reqwest::StatusCode;
use reqwest::blocking::{Body, Response};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Cursor, Read as _, Write as _};
use std::path::Path;
use std::time::Duration;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const ADDRESS: &str = "https://moogleworkshop.com/api/report";
const ISSUES: &str = "https://github.com/Yokimitsuro/moogle-workshop/issues/";
/// A file can take a while with a slow connection.
const LONGEST: Duration = Duration::from_secs(600);
/// All the saves of a game on a PC, or two slots of Kingdom Hearts III.
const LARGEST_FILE: u64 = 25_000_000;

/// Everything that is sent with the file. The player has seen it.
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
    /// How many bytes the file has.
    #[serde(default)]
    file: usize,
}

#[derive(Deserialize)]
struct Answer {
    url: String,
}

/// Says now, and not after writing everything, that a file is too large.
#[tauri::command]
pub(crate) fn check_report_file(path: &str) -> Result<(), String> {
    let info = fs::metadata(path).map_err(|error| error.to_string())?;
    if info.len() > LARGEST_FILE {
        return Err(format!("the file is too large to be sent: {path}"));
    }
    Ok(())
}

/// Returns the page of the new issue.
#[tauri::command]
pub(crate) async fn send_report(report: Report, file: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || send(report, file.as_deref()))
        .await
        .map_err(|error| error.to_string())?
}

fn send(report: Report, file: Option<&str>) -> Result<String, String> {
    let file = match file {
        Some(path) => {
            check_report_file(path)?;
            as_zip(Path::new(path)).map_err(|error| error.to_string())?
        }
        None => Vec::new(),
    };
    let (length, body) = body(report, file)?;
    let request = crate::github::client()?.post(ADDRESS);
    let request = request.header("X-Report-Length", length).body(body);
    let answer = request.timeout(LONGEST).send();
    let answer = answer.map_err(|error| format!("The report could not be sent: {error}"))?;
    read(answer)
}

/// The report, and then the file as it is. The length is the one of the report.
fn body(mut report: Report, file: Vec<u8>) -> Result<(usize, Body), String> {
    report.file = file.len();
    let mut bytes = serde_json::to_vec(&report).map_err(|error| error.to_string())?;
    let length = bytes.len();
    bytes.extend(file);
    Ok((length, bytes.into()))
}

/// A save is often almost empty, so it gets much smaller.
fn as_zip(path: &Path) -> io::Result<Vec<u8>> {
    let mut contents = Vec::new();
    let mut file = File::open(path)?.take(LARGEST_FILE);
    file.read_to_end(&mut contents)?;
    if contents.starts_with(b"PK\x03\x04") {
        return Ok(contents);
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    archive.start_file(name, SimpleFileOptions::default())?;
    archive.write_all(&contents)?;
    Ok(archive.finish()?.into_inner())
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
    use zip::ZipArchive;

    #[test]
    fn the_file_goes_after_the_report_and_always_as_a_zip() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("KHFM_WW.png");
        fs::write(&path, vec![0; 2_000_000]).unwrap();
        let zipped = as_zip(&path).unwrap();
        assert!(zipped.len() < 10_000);
        let mut archive = ZipArchive::new(Cursor::new(&zipped)).unwrap();
        assert_eq!(archive.by_index(0).unwrap().name(), "KHFM_WW.png");
        // One that is already a ZIP is not put inside another one.
        let other = temp.path().join("saves.zip");
        fs::write(&other, &zipped).unwrap();
        assert_eq!(as_zip(&other).unwrap(), zipped);

        let report = r#"{"id":"1","text":"It closes.","game":null,"version":"0.1.81","system":"Linux","language":"en","pictures":[]}"#;
        let (length, sent) = body(serde_json::from_str(report).unwrap(), zipped.clone()).unwrap();
        let (text, file) = sent.as_bytes().unwrap().split_at(length);
        let text: serde_json::Value = serde_json::from_slice(text).unwrap();
        assert_eq!(text["file"], zipped.len());
        assert_eq!(text["text"], "It closes.");
        assert_eq!(file, zipped);
    }

    #[test]
    fn a_file_that_is_too_large_is_refused_before_it_is_read() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("save.bin");
        let file = File::create(&path).unwrap();
        file.set_len(LARGEST_FILE).unwrap();
        check_report_file(path.to_str().unwrap()).unwrap();
        file.set_len(LARGEST_FILE + 1).unwrap();
        assert!(check_report_file(path.to_str().unwrap()).is_err());
        assert!(check_report_file(temp.path().join("none").to_str().unwrap()).is_err());
    }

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
