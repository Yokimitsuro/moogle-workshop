//! Bounded downloads for immutable, allow-listed release artifacts.

use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

pub struct Spec<'a> {
    pub url: &'a str,
    pub size: usize,
    pub sha256: &'a str,
    pub cache_name: &'a str,
    pub label: &'a str,
}

pub fn load(
    spec: &Spec<'_>,
    cache: &Path,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<Vec<u8>, String> {
    let source = reqwest::Url::parse(spec.url).map_err(|error| error.to_string())?;
    if source.scheme() != "https"
        || source.username() != ""
        || source.password().is_some()
        || source.port().is_some()
        || source.host_str() != Some("github.com")
    {
        return Err(format!("Unapproved {} download URL", spec.label));
    }
    if Path::new(spec.cache_name).components().count() != 1 {
        return Err("Invalid pinned download cache name".into());
    }
    if !progress(0, spec.size as u64) {
        return Err(format!("{} download cancelled", spec.label));
    }
    std::fs::create_dir_all(cache).map_err(|error| error.to_string())?;
    let destination = cache.join(spec.cache_name);
    if destination
        .try_exists()
        .map_err(|error| error.to_string())?
    {
        let metadata =
            std::fs::symlink_metadata(&destination).map_err(|error| error.to_string())?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(format!("Invalid cached {} artifact", spec.label));
        }
        let mut bytes = Vec::with_capacity(spec.size);
        let mut file = File::open(&destination).map_err(|error| error.to_string())?;
        let mut chunk = [0_u8; 16 * 1024];
        loop {
            if !progress(bytes.len() as u64, spec.size as u64) {
                return Err(format!("{} download cancelled", spec.label));
            }
            let count = file.read(&mut chunk).map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            if bytes.len() + count > spec.size {
                return Err(format!(
                    "Cached {} artifact exceeds its pinned size",
                    spec.label
                ));
            }
            bytes.extend_from_slice(&chunk[..count]);
        }
        verify(spec, &bytes)?;
        if !progress(bytes.len() as u64, spec.size as u64) {
            return Err(format!("{} download cancelled", spec.label));
        }
        return Ok(bytes);
    }

    let client = reqwest::blocking::Client::builder()
        .user_agent("MoogleWorkshop/0.1")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let url = attempt.url();
            if attempt.previous().len() <= 3
                && url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none()
                && matches!(
                    url.host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                attempt.follow()
            } else {
                attempt.error("Unapproved release download redirect")
            }
        }))
        .build()
        .map_err(|error| error.to_string())?;
    let mut response = client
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

    let mut bytes = Vec::with_capacity(spec.size);
    let mut chunk = [0_u8; 16 * 1024];
    loop {
        if !progress(bytes.len() as u64, spec.size as u64) {
            return Err(format!("{} download cancelled", spec.label));
        }
        let count = response
            .read(&mut chunk)
            .map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        if bytes.len() + count > spec.size {
            return Err(format!("{} download exceeds its pinned size", spec.label));
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    verify(spec, &bytes)?;
    if !progress(bytes.len() as u64, spec.size as u64) {
        return Err(format!("{} download cancelled", spec.label));
    }

    let mut temporary =
        tempfile::NamedTempFile::new_in(cache).map_err(|error| error.to_string())?;
    temporary
        .write_all(&bytes)
        .map_err(|error| error.to_string())?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    match temporary.persist_noclobber(&destination) {
        Ok(_) => (),
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(error) => return Err(error.error.to_string()),
    }
    Ok(bytes)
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
