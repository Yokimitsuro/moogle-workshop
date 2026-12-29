//! Store-independent, read-only validation of the PC product roots.

use moogle_domain::{DetectionEvidence, InstallPath};
use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeHeader, PeKind, inspect_pe};
use moogle_product_catalog::{KhProduct, game_by_id, product_by_id};
use std::fs::File;
use std::path::{Path, PathBuf};
use thiserror::Error;

const MAX_ROOT_PATH_BYTES: usize = 4096;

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

/// Read-only executable filename rules for one product.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductProbe {
    /// Stable Moogle Workshop product ID.
    pub product_id: &'static str,
    /// Alternative collection-level executable paths, relative to the product root.
    pub executable_candidates: &'static [&'static str],
}

/// The only product-root probes performed by the initial manager.
pub const PRODUCT_PROBES: &[ProductProbe] = &[
    ProductProbe {
        product_id: "kh-1.5-2.5",
        executable_candidates: &["KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe"],
    },
    ProductProbe {
        product_id: "kh-2.8",
        executable_candidates: &["KINGDOM HEARTS HD 2.8 Final Chapter Prologue.exe"],
    },
    ProductProbe {
        product_id: "kh3",
        executable_candidates: &[
            "KINGDOM HEARTS III.exe",
            "KINGDOM HEARTS III/Binaries/Win64/KINGDOM HEARTS III.exe",
        ],
    },
    ProductProbe {
        product_id: "kh-mom",
        executable_candidates: &["KINGDOM HEARTS Melody of Memory.exe"],
    },
    ProductProbe {
        product_id: "kh-days-port",
        executable_candidates: &["khdays-native.exe"],
    },
    ProductProbe {
        product_id: "kh-coded-port",
        executable_candidates: &["KH coded.exe"],
    },
];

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

/// Store-independent product-root validation report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    /// Product selected by store discovery or the user.
    pub product: &'static KhProduct,
    /// Canonical existing installation root.
    pub root: PathBuf,
    /// Candidates attempted in deterministic order.
    pub candidates: Vec<CandidateEvidence>,
}

impl ValidationReport {
    /// Returns the first positively matched marker.
    #[must_use]
    pub fn matched(&self) -> Option<&CandidateEvidence> {
        self.candidates
            .iter()
            .find(|candidate| matches!(&candidate.state, CandidateState::Matched(_)))
    }

    /// Whether this root passed collection-level validation.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.matched().is_some()
    }

    /// Converts the positive marker into adapter-neutral evidence.
    #[must_use]
    pub fn positive_evidence(&self) -> Vec<DetectionEvidence> {
        let Some(candidate) = self.matched() else {
            return Vec::new();
        };
        let CandidateState::Matched(header) = &candidate.state else {
            return Vec::new();
        };
        vec![
            DetectionEvidence {
                kind: "pc.install-root".to_owned(),
                path: self.root.clone(),
                observed: self.product.id.to_owned(),
            },
            DetectionEvidence {
                kind: "pc.collection-executable".to_owned(),
                path: candidate.path.clone(),
                observed: candidate.relative_path.as_path().display().to_string(),
            },
            DetectionEvidence {
                kind: "pe.structure".to_owned(),
                path: candidate.path.clone(),
                observed: format!(
                    "amd64;pe32+;sections={};coff-timestamp={}",
                    header.number_of_sections, header.timestamp
                ),
            },
        ]
    }
}

/// Failure before any bounded marker candidates can be inspected.
#[derive(Debug, Error)]
pub enum ValidationError {
    /// Product ID is outside the canonical product catalog.
    #[error("unknown product '{0}'")]
    UnknownProduct(String),
    /// A catalog product has no corresponding executable probe.
    #[error("product '{0}' has no PC installation probe")]
    MissingProbe(String),
    /// Root is empty, relative, or unreasonably long.
    #[error("installation root must be a bounded absolute path")]
    UnsafeRoot,
    /// Root does not name an existing directory.
    #[error("installation root does not exist or is not a directory: {0}")]
    MissingRoot(PathBuf),
    /// The existing root cannot be canonicalized.
    #[error("cannot canonicalize installation root '{}': {source}", path.display())]
    CanonicalizeRoot {
        /// Supplied root.
        path: PathBuf,
        /// Filesystem failure.
        #[source]
        source: std::io::Error,
    },
    /// A built-in candidate violated the safe relative-path contract.
    #[error("invalid built-in executable marker '{0}'")]
    InvalidProbePath(&'static str),
}

/// Finds the marker probe for one stable product ID.
#[must_use]
pub fn probe_by_product_id(product_id: &str) -> Option<&'static ProductProbe> {
    PRODUCT_PROBES
        .iter()
        .find(|probe| probe.product_id == product_id)
}

/// Validates an existing product root using default resource bounds.
pub fn validate_product_root(
    product_id: &str,
    root: &Path,
) -> Result<ValidationReport, ValidationError> {
    validate_product_root_with_limits(product_id, root, &ValidationLimits::default())
}

/// Validates an existing product root without store metadata or writes.
pub fn validate_product_root_with_limits(
    product_id: &str,
    root: &Path,
    limits: &ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let product = product_by_id(product_id)
        .ok_or_else(|| ValidationError::UnknownProduct(product_id.to_owned()))?;
    let probe = probe_by_product_id(product_id)
        .ok_or_else(|| ValidationError::MissingProbe(product_id.to_owned()))?;
    if root.as_os_str().is_empty()
        || !root.is_absolute()
        || root.to_string_lossy().len() > MAX_ROOT_PATH_BYTES
    {
        return Err(ValidationError::UnsafeRoot);
    }
    if !root.is_dir() {
        return Err(ValidationError::MissingRoot(root.to_path_buf()));
    }
    let canonical_root =
        std::fs::canonicalize(root).map_err(|source| ValidationError::CanonicalizeRoot {
            path: root.to_path_buf(),
            source,
        })?;

    let mut candidates = Vec::with_capacity(probe.executable_candidates.len());
    for raw_relative in probe.executable_candidates {
        let relative_path = InstallPath::new(PathBuf::from(raw_relative))
            .map_err(|_| ValidationError::InvalidProbePath(raw_relative))?;
        let path = canonical_root.join(relative_path.as_path());
        let state = inspect_candidate(&canonical_root, &path, limits);
        let matched = matches!(state, CandidateState::Matched(_));
        candidates.push(CandidateEvidence {
            relative_path,
            path,
            state,
        });
        if matched {
            break;
        }
    }

    Ok(ValidationReport {
        product,
        root: canonical_root,
        candidates,
    })
}

/// Resolves a concrete title, never falling back to the collection launcher.
pub fn validate_game_executable(
    product_id: &str,
    game_id: &str,
    root: &Path,
) -> Result<PathBuf, String> {
    let game = game_by_id(game_id).ok_or_else(|| "Juego desconocido".to_owned())?;
    if game.product_id != product_id {
        return Err("El juego no pertenece a esta instalación".to_owned());
    }
    let report = validate_product_root(product_id, root).map_err(|error| error.to_string())?;
    if !report.is_valid() {
        return Err("La instalación no supera la validación".to_owned());
    }
    for candidate in game.executable_candidates {
        let path = report.root.join(candidate);
        if matches!(
            inspect_candidate(&report.root, &path, &ValidationLimits::default()),
            CandidateState::Matched(_)
        ) {
            let canonical = std::fs::canonicalize(path).map_err(|error| error.to_string())?;
            if canonical.starts_with(&report.root) {
                return Ok(canonical);
            }
        }
    }
    Err(format!(
        "No se encontró un ejecutable válido de {}. No se abrirá el launcher de la colección.",
        game.display_name
    ))
}

fn inspect_candidate(root: &Path, path: &Path, limits: &ValidationLimits) -> CandidateState {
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
