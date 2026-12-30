//! Downloads a file of the last release of a repository.

use moogle_modding_tools::{Release, ReleaseFile};
use reqwest::{StatusCode, Url};
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use super::client::{client, is_github};
use crate::github::{body, get};

/// Enough for the largest tools with a slow connection.
const TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);
const MAX_RELEASE_BYTES: u64 = 4 * 1024 * 1024;

pub(crate) fn last_release(repository: &str) -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{repository}/releases/latest");
    let answer = get(&url)?;
    match answer.status() {
        StatusCode::NOT_FOUND => Err("This tool has no published version yet".into()),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            Err("GitHub download limit reached".into())
        }
        _ => Release::read(&body(answer, MAX_RELEASE_BYTES)?).map_err(|error| error.to_string()),
    }
}

/// `progress` gets the bytes so far and the total.
pub(crate) fn download(
    repository: &str,
    file: &ReleaseFile,
    output: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<(), String> {
    let url = address(repository, &file.url)?;
    let response = client(TIMEOUT)?
        .get(url)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(crate::github::unreachable)?;
    let mut output = File::create_new(output).map_err(|error| error.to_string())?;
    copy(response, file, &mut output, progress)?;
    output.sync_all().map_err(|error| error.to_string())
}

/// The file must be in the releases of its own repository.
fn address(repository: &str, url: &str) -> Result<Url, String> {
    let url = Url::parse(url).map_err(|error| error.to_string())?;
    let releases = format!("/{repository}/releases/download/").to_lowercase();
    if !is_github(&url) || !url.path().to_lowercase().starts_with(&releases) {
        return Err("Unapproved tool download address".into());
    }
    Ok(url)
}

fn copy(
    mut input: impl Read,
    file: &ReleaseFile,
    output: &mut dyn Write,
    progress: &dyn Fn(u64, u64),
) -> Result<(), String> {
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    let mut done = 0;
    loop {
        progress(done, file.size);
        let read = input
            .read(&mut buffer)
            .map_err(crate::github::unreachable)?;
        if read == 0 {
            break;
        }
        done += read as u64;
        if done > file.size {
            return Err(damaged());
        }
        digest.update(&buffer[..read]);
        output
            .write_all(&buffer[..read])
            .map_err(|error| error.to_string())?;
    }
    let digest = format!("{:x}", digest.finalize());
    let is_expected = file.sha256.as_ref().is_none_or(|sha256| *sha256 == digest);
    if done != file.size || !is_expected {
        return Err(damaged());
    }
    Ok(())
}

fn damaged() -> String {
    "The download of the tool is damaged".into()
}

/// The browsers do the same, so Windows checks the program the first time that it opens. Some
/// disks cannot save the mark.
pub(crate) fn mark_as_downloaded(program: &Path, url: &str) {
    #[cfg(windows)]
    {
        let mut mark = program.as_os_str().to_owned();
        mark.push(":Zone.Identifier");
        let text = format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={url}\r\n");
        let _ = std::fs::write(mark, text);
    }
    #[cfg(not(windows))]
    let _ = (program, url);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(size: u64, sha256: Option<&str>) -> ReleaseFile {
        ReleaseFile {
            name: "tool.zip".into(),
            label: None,
            size,
            sha256: sha256.map(str::to_owned),
            url: String::new(),
        }
    }

    #[test]
    fn only_the_published_file_is_accepted() {
        const TOOL: &str = "f8b4f441eed590c94aeb71c48a4e256fd4eae7dc2d8c73ddb8be88de7eb6ed22";
        let digest = format!("{:x}", Sha256::digest(b"tool"));
        let copied = |file: &ReleaseFile| copy(&b"tool"[..], file, &mut Vec::new(), &|_, _| ());
        assert!(copied(&file(4, None)).is_ok());
        assert!(copied(&file(4, Some(&digest))).is_ok());
        assert!(copied(&file(4, Some(TOOL))).is_err());
        assert!(copied(&file(3, None)).is_err());
        assert!(copied(&file(5, None)).is_err());
    }

    #[test]
    fn a_tool_cannot_send_to_another_place() {
        let good = "https://github.com/aqua/editor/releases/download/v1/Editor.zip";
        assert!(address("Aqua/Editor", good).is_ok());
        for bad in [
            "http://github.com/Aqua/Editor/releases/download/v1/Editor.zip",
            "https://example.com/Aqua/Editor/releases/download/v1/Editor.zip",
            "https://github.com/Riku/Editor/releases/download/v1/Editor.zip",
            "https://github.com/Aqua/Editor/../../Riku/x/releases/download/v1/a.zip",
            "https://user@github.com/Aqua/Editor/releases/download/v1/Editor.zip",
        ] {
            assert!(address("Aqua/Editor", bad).is_err(), "{bad}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_sees_that_a_program_was_downloaded() {
        let temp = tempfile::tempdir().unwrap();
        let program = temp.path().join("Tool.exe");
        std::fs::write(&program, "program").unwrap();
        super::mark_as_downloaded(&program, "https://github.com/a/b");
        let mark = temp.path().join("Tool.exe:Zone.Identifier");
        let mark = std::fs::read_to_string(mark).unwrap();
        assert!(mark.contains("ZoneId=3\r\n"));
        assert_eq!(std::fs::read(&program).unwrap(), b"program");
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
    }
}
