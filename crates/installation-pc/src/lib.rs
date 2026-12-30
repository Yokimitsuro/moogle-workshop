//! Checks that a folder has the game that it should have. It changes nothing.

mod candidate;
mod error;
mod probes;
mod report;
mod validate;

pub use candidate::{CandidateEvidence, CandidateState, ValidationLimits};
pub use error::ValidationError;
pub use probes::{PRODUCT_PROBES, ProductProbe, probe_by_product_id};
pub use report::ValidationReport;
pub use validate::{
    validate_game_executable, validate_product_root, validate_product_root_with_limits,
};
