//! The list of files of a prepared profile.

use moogle_domain::Digest;
use std::collections::BTreeSet;
use std::path::Path;

use super::folders::ensure_node;
use crate::error::{Error, Result};
use crate::lua_backend::files::PANACEA_MOD_DIR;
use crate::lua_backend::inputs::MAX_PLUGINS;
use crate::lua_backend::overlays::MAX_OVERLAYS;

pub(super) const MARKER: &str = "manifest-v1.txt";
const HEADER: &str = "moogle-profile-cache-v1";
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;

pub(super) struct Record {
    pub(super) relative: String,
    pub(super) size: u64,
    pub(super) digest: Digest,
}

pub(super) fn relative_path(destination: &str) -> Result<String> {
    let destination = destination.replace('\\', "/");
    let value = destination
        .strip_prefix(&format!("{PANACEA_MOD_DIR}/"))
        .ok_or(Error::Invalid("profile cache destination"))?;
    if value.is_empty()
        || value.len() > 4_096
        || value.split('/').any(|component| {
            component.is_empty()
                || component == "."
                || component == ".."
                || component.len() > 255
                || component.contains(':')
                || component.chars().any(char::is_control)
        })
    {
        return Err(Error::Invalid("profile cache destination"));
    }
    Ok(value.to_owned())
}

/// Sorts the files. Two names that are the same file for Windows are an error.
pub(super) fn sorted(mut records: Vec<Record>) -> Result<Vec<Record>> {
    if records.len() > MAX_OVERLAYS.saturating_add(MAX_PLUGINS) {
        return Err(Error::Invalid("profile cache entry limit"));
    }
    records.sort_by(|left, right| left.relative.cmp(&right.relative));
    let mut names = BTreeSet::new();
    if !records
        .iter()
        .all(|record| names.insert(record.relative.to_ascii_lowercase()))
    {
        return Err(Error::Invalid("duplicate profile cache destination"));
    }
    Ok(records)
}

pub(super) fn manifest(key: Digest, records: &[Record]) -> String {
    let mut manifest = format!("{HEADER}\nselection={key}\n");
    for record in records {
        manifest.push_str(&format!(
            "{}\t{}\t{}\n",
            record.digest, record.size, record.relative
        ));
    }
    manifest
}

pub(super) fn read_manifest(directory: &Path, key: Digest) -> Result<Vec<Record>> {
    ensure_node(directory, true)?;
    let marker = directory.join(MARKER);
    let length = ensure_node(&marker, false)?.len();
    if length == 0 || length > MAX_MANIFEST {
        return Err(Error::Invalid("profile cache manifest size limit"));
    }
    let manifest = std::fs::read_to_string(marker)
        .map_err(|_| Error::Invalid("profile cache manifest must be UTF-8"))?;
    let mut lines = manifest.lines();
    if lines.next() != Some(HEADER) || lines.next() != Some(format!("selection={key}").as_str()) {
        return Err(Error::Changed);
    }
    let mut records = Vec::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let mut fields = line.splitn(3, '\t');
        let digest = fields
            .next()
            .and_then(|value| value.parse::<Digest>().ok())
            .ok_or(Error::Invalid("profile cache manifest digest"))?;
        let size = fields
            .next()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or(Error::Invalid("profile cache manifest size"))?;
        let relative = fields
            .next()
            .ok_or(Error::Invalid("profile cache manifest path"))?;
        records.push(Record {
            relative: relative_path(&format!("{PANACEA_MOD_DIR}/{relative}"))?,
            size,
            digest,
        });
    }
    if records.is_empty() {
        return Err(Error::Changed);
    }
    sorted(records)
}
