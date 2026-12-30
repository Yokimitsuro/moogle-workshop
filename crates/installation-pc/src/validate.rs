use crate::candidate::{CandidateEvidence, CandidateState, ValidationLimits, inspect_candidate};
use crate::error::ValidationError;
use crate::probes::probe_by_product_id;
use crate::report::ValidationReport;
use moogle_domain::InstallPath;
use moogle_product_catalog::{game_by_id, product_by_id};
use std::path::{Path, PathBuf};

const MAX_ROOT_PATH_BYTES: usize = 4096;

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
