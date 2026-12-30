//! Checks one program of the folder, and never runs it.

use moogle_domain::InstallPath;
use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeHeader, PeKind, inspect_pe};
use std::fs::File;
use std::path::{Path, PathBuf};

/// Bounded inputs for executable marker inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationLimits {
    /// Largest executable marker accepted.
    pub max_marker_bytes: u64,
    /// Largest allowed DOS-to-PE header offset.
    pub max_pe_offset: u64,
}

impl Default for ValidationLimits {
    fn default() -> Self {
        Self {
            max_marker_bytes: 512 * 1024 * 1024,
            max_pe_offset: DEFAULT_MAX_PE_OFFSET,
        }
    }
}

/// Outcome of inspecting one marker candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateState {
    /// The candidate is not a regular file below the root.
    Missing,
    /// A file exists but cannot be accepted as a bounded AMD64 PE32+ program.
    Rejected(String),
    /// The candidate passed structural inspection.
    Matched(PeHeader),
}

/// Evidence retained for one attempted collection marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateEvidence {
    /// Validated path relative to the installation root.
    pub relative_path: InstallPath,
    /// Joined path used for read-only inspection.
    pub path: PathBuf,
    /// Structural inspection outcome.
    pub state: CandidateState,
}

pub(crate) fn inspect_candidate(
    root: &Path,
    path: &Path,
    limits: &ValidationLimits,
) -> CandidateState {
    if !path.is_file() {
        return CandidateState::Missing;
    }
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => return CandidateState::Rejected(format!("cannot read metadata: {error}")),
    };
    if metadata.len() == 0 || metadata.len() > limits.max_marker_bytes {
        return CandidateState::Rejected(format!(
            "file size {} is outside 1..={}",
            metadata.len(),
            limits.max_marker_bytes
        ));
    }
    let canonical_path = match std::fs::canonicalize(path) {
        Ok(canonical_path) => canonical_path,
        Err(error) => return CandidateState::Rejected(format!("cannot resolve path: {error}")),
    };
    if !canonical_path.starts_with(root) {
        return CandidateState::Rejected("resolved path escapes the installation root".to_owned());
    }
    let mut file = match File::open(&canonical_path) {
        Ok(file) => file,
        Err(error) => return CandidateState::Rejected(format!("cannot open file: {error}")),
    };
    let header = match inspect_pe(&mut file, limits.max_pe_offset) {
        Ok(header) => header,
        Err(error) => return CandidateState::Rejected(error.to_string()),
    };
    if header.machine != Machine::Amd64 {
        return CandidateState::Rejected("PE machine is not AMD64".to_owned());
    }
    if header.kind != PeKind::Pe32Plus {
        return CandidateState::Rejected("executable is not PE32+".to_owned());
    }
    if !header.is_program() {
        return CandidateState::Rejected("PE is not a program image".to_owned());
    }
    CandidateState::Matched(header)
}
