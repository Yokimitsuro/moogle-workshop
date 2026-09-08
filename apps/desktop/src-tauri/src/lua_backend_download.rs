//! Only the explicitly approved, pinned standalone runtime can be downloaded.
use moogle_adapter_kh1_pc::lua_backend::{ARCHIVE_SHA256, ARCHIVE_SIZE, DOWNLOAD};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    time::Duration,
};

pub fn load(cache: &Path, progress: &mut dyn FnMut(u64, u64) -> bool) -> Result<Vec<u8>, String> {
    if !progress(0, ARCHIVE_SIZE as u64) {
        return Err("Lua download cancelled".into());
    }
    std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let destination = cache.join(format!("{ARCHIVE_SHA256}.zip"));
    if destination.try_exists().map_err(|e| e.to_string())? {
        let mut bytes = Vec::new();
        File::open(&destination)
            .map_err(|e| e.to_string())?
            .take((ARCHIVE_SIZE + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        verify(&bytes)?;
        return Ok(bytes);
    }
    let client = reqwest::blocking::Client::builder()
        .user_agent("MoogleWorkshop/0.1")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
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
                attempt.error("Unapproved runtime download redirect")
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(DOWNLOAD)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?;
    if response
        .content_length()
        .is_some_and(|size| size != ARCHIVE_SIZE as u64)
    {
        return Err("Unexpected LuaBackend archive size".into());
    }
    let mut bytes = Vec::with_capacity(ARCHIVE_SIZE);
    let mut chunk = [0; 16 * 1024];
    loop {
        if !progress(bytes.len() as u64, ARCHIVE_SIZE as u64) {
            return Err("Lua download cancelled".into());
        }
        let count = response.read(&mut chunk).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        if bytes.len() + count > ARCHIVE_SIZE {
            return Err("LuaBackend download exceeds its pinned size".into());
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    verify(&bytes)?;
    if !progress(bytes.len() as u64, ARCHIVE_SIZE as u64) {
        return Err("Lua download cancelled".into());
    }
    let mut temp = tempfile::NamedTempFile::new_in(cache).map_err(|e| e.to_string())?;
    temp.write_all(&bytes).map_err(|e| e.to_string())?;
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    temp.persist_noclobber(destination)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}
fn verify(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() != ARCHIVE_SIZE || format!("{:x}", Sha256::digest(bytes)) != ARCHIVE_SHA256 {
        Err("LuaBackend archive does not match the pinned official release".into())
    } else {
        Ok(())
    }
}
