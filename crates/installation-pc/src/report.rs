use crate::candidate::{CandidateEvidence, CandidateState};
use moogle_product_catalog::KhProduct;
use std::path::PathBuf;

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
}
