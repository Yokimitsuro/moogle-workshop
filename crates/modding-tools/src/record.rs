//! What is saved of an installed tool.

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledTool {
    /// `Owner/Name` on GitHub.
    pub repository: String,
    pub version: String,
    pub title: String,
    pub description: Option<String>,
    pub games: Vec<String>,
    /// Without one, the folder of the tool opens.
    pub program: Option<String>,
    /// The files that came with it, and their SHA-256.
    pub files: BTreeMap<String, String>,
}

pub(crate) fn sha256(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(format!("{:x}", digest.finalize()));
        }
        digest.update(&buffer[..read]);
    }
}
