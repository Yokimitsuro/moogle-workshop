//! The file that keeps the approvals, next to the library.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::Manager;

use super::review::ExternalCode;

const SCHEMA_VERSION: u32 = 1;
pub(super) const MAX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Script,
    /// A file that a script loads, such as a DLL.
    Module,
    Plugin,
    /// A loader that runs or is downloaded.
    Runtime,
    /// A loader that is put aside while the profile is active.
    Replaced,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Approval {
    pub(super) kind: Kind,
    pub(super) game: String,
    pub(super) name: String,
    pub(super) digest: String,
}

/// The mods that brought a file, by identifier, with the name people know.
/// Loaders belong to no mod.
pub(super) type Mods = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    file: Approval,
    mods: Mods,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stored {
    schema_version: u32,
    approvals: Vec<Entry>,
}

pub(crate) struct ApprovedCode(PathBuf);

impl ApprovedCode {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self(path)
    }

    pub(super) fn load(&self) -> BTreeMap<Approval, Mods> {
        read(&self.0).unwrap_or_default()
    }

    pub(crate) fn remember(&self, code: &[ExternalCode]) -> std::io::Result<()> {
        let before = self.load();
        let mut known = before.clone();
        add(&mut known, code);
        if known == before {
            return Ok(());
        }
        if known.len() > MAX_ENTRIES {
            // Starting again only costs one more review of the older profiles.
            known.clear();
            add(&mut known, code);
        }
        let folder = self
            .0
            .parent()
            .ok_or_else(|| std::io::Error::other("approvals need a folder"))?;
        std::fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer_pretty(
            &mut file,
            &Stored {
                schema_version: SCHEMA_VERSION,
                approvals: known
                    .into_iter()
                    .map(|(file, mods)| Entry { file, mods })
                    .collect(),
            },
        )?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(&self.0).map_err(|error| error.error)?;
        Ok(())
    }

    pub(super) fn forget(&self) -> std::io::Result<()> {
        match std::fs::remove_file(&self.0) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

fn add(known: &mut BTreeMap<Approval, Mods>, code: &[ExternalCode]) {
    for item in code {
        known
            .entry(item.approval.clone())
            .or_default()
            .extend(item.origin.clone());
    }
}

fn read(path: &Path) -> Option<BTreeMap<Approval, Mods>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    let stored = serde_json::from_slice::<Stored>(&bytes).ok()?;
    (stored.schema_version == SCHEMA_VERSION && stored.approvals.len() <= MAX_ENTRIES).then(|| {
        stored
            .approvals
            .into_iter()
            .map(|entry| (entry.file, entry.mods))
            .collect()
    })
}

pub(crate) fn store(app: &tauri::AppHandle) -> Result<ApprovedCode, String> {
    let folder = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    Ok(ApprovedCode::new(folder.join("approved-code.json")))
}
