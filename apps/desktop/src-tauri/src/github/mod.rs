//! Asks GitHub for repositories, small files and the programs of the tools.

pub(crate) mod recent;
pub(crate) mod search;
pub(crate) mod topics;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use moogle_mod_package::{MAX_ICON_BYTES, image_mime};
use reqwest::StatusCode;
use reqwest::blocking::{Client, Response};
use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;
use tauri_plugin_opener::OpenerExt;

type Result<T> = std::result::Result<T, String>;

/// Names go into addresses, so they can only have the letters that GitHub allows.
pub(crate) fn checked_repository(name: &str) -> Result<&str> {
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

pub(crate) fn client() -> Result<&'static Client> {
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

pub(crate) fn unreachable(error: impl std::fmt::Display) -> String {
    format!("GitHub could not be reached: {error}")
}

pub(crate) fn get(url: &str) -> Result<Response> {
    client()?.get(url).send().map_err(unreachable)
}

pub(crate) fn body(response: Response, limit: u64) -> Result<Vec<u8>> {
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
        .map_err(unreachable)?;
    if bytes.len() as u64 > limit {
        return Err("The file from GitHub is too large".into());
    }
    Ok(bytes)
}

/// A file of the last commit. The repository must be checked.
pub(crate) fn file_url(repository: &str, name: &str) -> String {
    format!("https://raw.githubusercontent.com/{repository}/HEAD/{name}")
}

/// Mods and tools keep their picture in `icon.png`. Not having one, or one that cannot be read,
/// is normal.
pub(crate) fn picture(repository: &str) -> Option<Vec<u8>> {
    let response = get(&file_url(repository, "icon.png")).ok()?;
    let bytes = body(response, MAX_ICON_BYTES).ok()?;
    picture_mime(&bytes).map(|_| bytes)
}

fn picture_mime(bytes: &[u8]) -> Option<&'static str> {
    image_mime(bytes, 8_000_000)
}

/// The picture as the interface shows it.
pub(crate) fn picture_text(bytes: &[u8]) -> Option<String> {
    let mime = picture_mime(bytes)?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

/// The page is always GitHub's; the interface never passes an address.
#[tauri::command]
pub async fn open_repository(app: tauri::AppHandle, repository: String) -> Result<()> {
    let url = format!("https://github.com/{}", checked_repository(&repository)?);
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::checked_repository;

    #[test]
    fn only_plain_repository_names_become_addresses() {
        assert!(checked_repository("Zurphing/LUA_Multiple.Menus-2").is_ok());
        for name in [
            "Sora", "Sora/", "/Mod", "Sora/..", "../Mod", "a/b/c", "a/b?c", "a/b#c", "a/b c",
        ] {
            assert!(checked_repository(name).is_err(), "{name}");
        }
    }
}
