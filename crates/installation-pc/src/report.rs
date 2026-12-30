use crate::candidate::{CandidateEvidence, CandidateState};
use moogle_domain::DetectionEvidence;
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
