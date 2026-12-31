//! Lists the Lua scripts of a mod for the review. It never runs them.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use crate::error::ImportError;
use crate::files::{repository_path, safe_virtual_path};
use crate::manifest::LegacyManifest;

pub(crate) const MAX_SCRIPT_BYTES: u64 = 256 * 1024;
const MAX_REVIEW_BYTES: u64 = 4 * 1024 * 1024;
const MAX_SCRIPTS: usize = 128;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptReview {
    pub target: String,
    pub source: String,
    pub sha256: Option<String>,
    pub referenced_apis: Vec<String>,
    pub analysis_incomplete: bool,
}

pub(super) fn inspect(
    root: &Path,
    manifest: &LegacyManifest,
) -> Result<(Vec<ScriptReview>, bool), ImportError> {
    let mut scripts = Vec::new();
    let mut total = 0;
    for asset in manifest.assets.iter().filter(|asset| asset.is_used()) {
        if !asset.name.to_ascii_lowercase().ends_with(".lua")
            && !asset
                .source
                .iter()
                .any(|source| source.name.to_ascii_lowercase().ends_with(".lua"))
        {
            continue;
        }
        if scripts.len() == MAX_SCRIPTS {
            return Ok((scripts, true));
        }
        safe_virtual_path(&asset.name)?;
        if asset.source.len() != 1 || asset.method != "copy" {
            scripts.push(ScriptReview {
                target: asset.name.clone(),
                source: String::new(),
                sha256: None,
                referenced_apis: Vec::new(),
                analysis_incomplete: true,
            });
            continue;
        }
        let source = &asset.source[0].name;
        safe_virtual_path(source)?;
        let mut path = root.to_path_buf();
        // It can be missing, or in the files that are downloaded later.
        if !repository_path(root, source).exists() {
            continue;
        }
        for part in source.split('/') {
            path.push(part);
            if fs::symlink_metadata(&path)?.file_type().is_symlink() {
                return Err(ImportError::UnsupportedFile(source.clone()));
            }
        }
        let metadata = fs::metadata(&path)?;
        if !metadata.is_file() {
            return Err(ImportError::UnsupportedFile(source.clone()));
        }
        let mut review = ScriptReview {
            target: asset.name.clone(),
            source: source.clone(),
            sha256: None,
            referenced_apis: Vec::new(),
            analysis_incomplete: true,
        };
        if metadata.len() <= MAX_SCRIPT_BYTES && total + metadata.len() <= MAX_REVIEW_BYTES {
            let mut bytes = Vec::new();
            File::open(&path)?
                .take(MAX_SCRIPT_BYTES + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() as u64 > MAX_SCRIPT_BYTES {
                return Err(ImportError::TooLarge);
            }
            total += bytes.len() as u64;
            review.sha256 = Some(format!("{:x}", Sha256::digest(&bytes)));
            if let Ok(text) = std::str::from_utf8(&bytes) {
                review.referenced_apis = referenced_apis(text);
                review.analysis_incomplete = false;
            }
        }
        scripts.push(review);
    }
    Ok((scripts, false))
}

/// Known functions whose name appears in the script. It is only a hint: names in
/// comments also count, and a script can hide what it calls.
fn referenced_apis(text: &str) -> Vec<String> {
    const KNOWN: &[&str] = &[
        "_OnInit",
        "_OnFrame",
        "ReadByte",
        "ReadShort",
        "ReadInt",
        "ReadLong",
        "ReadFloat",
        "ReadString",
        "ReadArray",
        "WriteByte",
        "WriteShort",
        "WriteInt",
        "WriteLong",
        "WriteFloat",
        "WriteString",
        "WriteArray",
        "GetHertz",
        "ConsolePrint",
        "InitializeRPC",
        "UpdateDetails",
        "UpdateState",
        "UpdateLImage",
        "UpdateSImage",
        "require",
        "dofile",
        "loadfile",
        "load",
        "io",
        "os",
        "debug",
        "ffi",
    ];
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|token| KNOWN.contains(token))
        .map(str::to_owned)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventories_hooks_and_privileged_api_references_without_execution() {
        let apis = referenced_apis(
            "function _OnInit() InitializeRPC('example') end\nfunction _OnFrame() ReadByte(1) end",
        );
        assert!(apis.contains(&"ReadByte".to_owned()));
        assert!(apis.contains(&"InitializeRPC".to_owned()));
        assert!(apis.contains(&"_OnInit".to_owned()));
        assert!(!referenced_apis("MyReadByteHelper()").contains(&"ReadByte".to_owned()));
    }

    #[test]
    fn reviews_synthetic_source_and_limits_large_files() {
        let temp = tempfile::tempdir().unwrap();
        let source = "function _OnFrame() ConsolePrint('synthetic') end";
        fs::write(temp.path().join("test.lua"), source).unwrap();
        let manifest: LegacyManifest = serde_yaml_ng::from_str(
            "title: Test\nassets:\n- name: scripts/test.lua\n  method: copy\n  source:\n  - name: test.lua\n"
        ).unwrap();
        let (review, truncated) = inspect(temp.path(), &manifest).unwrap();
        assert!(!truncated);
        assert!(!review[0].analysis_incomplete);
        assert_eq!(
            review[0].sha256,
            Some(format!("{:x}", Sha256::digest(source.as_bytes())))
        );
        File::create(temp.path().join("test.lua"))
            .unwrap()
            .set_len(MAX_SCRIPT_BYTES + 1)
            .unwrap();
        let (review, _) = inspect(temp.path(), &manifest).unwrap();
        assert!(review[0].analysis_incomplete);
        assert!(review[0].sha256.is_none());
    }

    #[test]
    fn ignores_ps2_only_scripts_during_pc_review() {
        let temp = tempfile::tempdir().unwrap();
        let manifest = crate::manifest::parse(
            b"title: Test\nassets:\n- name: scripts/ignored.lua\n  method: copy\n  platform: ps2\n  source:\n  - name: absent.lua\n",
        )
        .unwrap();
        let (review, truncated) = inspect(temp.path(), &manifest).unwrap();
        assert!(review.is_empty());
        assert!(!truncated);
    }
}
