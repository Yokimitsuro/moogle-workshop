//! Downloads a file that is always the same, and keeps a copy.

use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::time::Duration;

pub struct Spec<'a> {
    pub url: &'a str,
    pub size: usize,
    pub sha256: &'a str,
    pub cache_name: &'a str,
    pub label: &'a str,
}

type Progress<'a> = dyn FnMut(u64, u64) -> bool + 'a;

pub fn load(spec: &Spec<'_>, cache: &Path, progress: &mut Progress<'_>) -> Result<Vec<u8>, String> {
    check_address(spec)?;
    if Path::new(spec.cache_name).components().count() != 1 {
        return Err("Invalid pinned download cache name".into());
    }
    if !progress(0, spec.size as u64) {
        return Err(cancelled(spec));
    }
    std::fs::create_dir_all(cache).map_err(|error| error.to_string())?;
    let destination = cache.join(spec.cache_name);
    if destination
        .try_exists()
        .map_err(|error| error.to_string())?
    {
        return read_cached(spec, &destination, progress);
    }
    let bytes = download(spec, progress)?;
    save(&bytes, cache, &destination)?;
    Ok(bytes)
}

fn cancelled(spec: &Spec<'_>) -> String {
    format!("{} download cancelled", spec.label)
}

fn is_plain(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
}

fn check_address(spec: &Spec<'_>) -> Result<(), String> {
    let url = reqwest::Url::parse(spec.url).map_err(|error| error.to_string())?;
    if !is_plain(&url) || url.host_str() != Some("github.com") {
        return Err(format!("Unapproved {} download URL", spec.label));
    }
    Ok(())
}

fn read_cached(
    spec: &Spec<'_>,
    path: &Path,
    progress: &mut Progress<'_>,
) -> Result<Vec<u8>, String> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(format!("Invalid cached {} artifact", spec.label));
    }
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    read_all(spec, &mut file, progress, || {
        format!("Cached {} artifact exceeds its pinned size", spec.label)
    })
}

fn download(spec: &Spec<'_>, progress: &mut Progress<'_>) -> Result<Vec<u8>, String> {
    let mut response = client()?
        .get(spec.url)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|error| error.to_string())?;
    if response
        .content_length()
        .is_some_and(|size| size != spec.size as u64)
    {
        return Err(format!("Unexpected {} archive size", spec.label));
    }
    read_all(spec, &mut response, progress, || {
        format!("{} download exceeds its pinned size", spec.label)
    })
}

/// GitHub sends the files from other addresses. Only those are accepted.
fn client() -> Result<reqwest::blocking::Client, String> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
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
    reqwest::blocking::Client::builder()
        .user_agent("MoogleWorkshop/0.1")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .redirect(policy)
        .build()
        .map_err(|error| error.to_string())
}

/// Reads until the end. It must be the expected file.
fn read_all(
    spec: &Spec<'_>,
    input: &mut dyn Read,
    progress: &mut Progress<'_>,
    too_large: impl Fn() -> String,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::with_capacity(spec.size);
    let mut chunk = [0_u8; 16 * 1024];
    loop {
        if !progress(bytes.len() as u64, spec.size as u64) {
            return Err(cancelled(spec));
        }
        let count = input.read(&mut chunk).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        if bytes.len() + count > spec.size {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    verify(spec, &bytes)?;
    Ok(bytes)
}

fn save(bytes: &[u8], cache: &Path, destination: &Path) -> Result<(), String> {
    let mut temporary =
        tempfile::NamedTempFile::new_in(cache).map_err(|error| error.to_string())?;
    temporary
        .write_all(bytes)
        .map_err(|error| error.to_string())?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    match temporary.persist_noclobber(destination) {
        Ok(_) => (),
        Err(error) if error.error.kind() == ErrorKind::AlreadyExists => (),
        Err(error) => return Err(error.error.to_string()),
    }
    Ok(())
}

fn verify(spec: &Spec<'_>, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() != spec.size || format!("{:x}", Sha256::digest(bytes)) != spec.sha256 {
        Err(format!(
            "{} archive does not match the pinned official release",
            spec.label
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_size_and_digest() {
        let spec = Spec {
            url: "https://github.com/example/release",
            size: 4,
            sha256: "00",
            cache_name: "release.zip",
            label: "test",
        };
        assert!(verify(&spec, b"bad").is_err());
        assert!(verify(&spec, b"nope").is_err());
    }
}
