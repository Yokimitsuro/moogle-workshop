//! The list of files that this application put in a folder. It is in the folder itself, so it
//! goes wherever the folder goes.

use moogle_domain::Digest;
use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::Path;

use super::plan::ModFolder;
use crate::error::Result;

pub(super) const RECORD: &str = "moogle-workshop.txt";
const NOTE: &str = "# Moogle Workshop made this folder. Put your changes in another one.";
const MOD: &str = "mod = ";
const MAX_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Record {
    /// The identifier of the mod.
    pub(super) id: String,
    pub(super) files: BTreeMap<String, (Digest, u64)>,
}

impl Record {
    pub(super) fn of(folder: &ModFolder) -> Self {
        let files = folder.files.iter();
        Self {
            id: folder.id.clone(),
            files: files
                .map(|(path, content)| (path.clone(), (content.digest, content.size)))
                .collect(),
        }
    }

    pub(super) fn write(&self, folder: &Path) -> Result<()> {
        let mut text = format!("{NOTE}\n{MOD}{}\n", self.id);
        for (path, (digest, size)) in &self.files {
            text.push_str(&format!("{digest} {size} {path}\n"));
        }
        Ok(std::fs::write(folder.join(RECORD), text)?)
    }

    /// `None` when it is missing or damaged.
    pub(super) fn read(folder: &Path) -> Option<Self> {
        let mut text = String::new();
        std::fs::File::open(folder.join(RECORD))
            .ok()?
            .take(MAX_BYTES)
            .read_to_string(&mut text)
            .ok()?;
        let mut lines = text.lines().filter(|line| !line.starts_with('#'));
        let id = lines.next()?.strip_prefix(MOD)?.to_owned();
        let mut files = BTreeMap::new();
        for line in lines {
            let mut fields = line.splitn(3, ' ');
            let digest = fields.next()?.parse().ok()?;
            let size = fields.next()?.parse().ok()?;
            files.insert(fields.next()?.to_owned(), (digest, size));
        }
        Some(Self { id, files })
    }
}
