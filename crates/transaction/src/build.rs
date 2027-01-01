//! The files that a game adapter prepared.

use moogle_domain::{Digest, InstallPath, PatchPlan, PlanId};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedChange {
    /// Its path in the game.
    pub destination: InstallPath,
    /// Its path in the folder of the adapter. The file is not needed there when the game already
    /// has the same one, and then it stays.
    pub staged_path: InstallPath,
    pub new_digest: Digest,
    /// `None` if the game does not have the file.
    pub original_digest: Option<Digest>,
}

impl StagedChange {
    /// The game already has this file, and the adapter did not prepare another one.
    #[must_use]
    pub fn is_already_there(&self, staging_root: &Path) -> bool {
        self.original_digest == Some(self.new_digest)
            && !staging_root.join(self.staged_path.as_path()).exists()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedBuild {
    pub plan_id: PlanId,
    /// The folder of the adapter.
    pub staging_root: PathBuf,
    pub changes: Vec<StagedChange>,
}

impl StagedBuild {
    /// Checks that the files belong to a plan and are not repeated.
    pub fn validate_for(&self, plan: &PatchPlan) -> Result<(), StagedBuildError> {
        if self.plan_id != plan.id() {
            return Err(StagedBuildError::PlanMismatch {
                expected: plan.id(),
                actual: self.plan_id,
            });
        }

        let mut destinations = BTreeSet::new();
        for change in &self.changes {
            if !destinations.insert(change.destination.clone()) {
                return Err(StagedBuildError::DuplicateDestination(
                    change.destination.clone(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StagedBuildError {
    #[error("staged build belongs to plan {actual}, expected {expected}")]
    PlanMismatch { expected: PlanId, actual: PlanId },
    #[error("staged build contains duplicate destination '{0:?}'")]
    DuplicateDestination(InstallPath),
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::InstallationId;

    #[test]
    fn staged_build_rejects_duplicate_destinations() {
        let installation = InstallationId::new();
        let plan = PatchPlan::new(installation, Vec::new()).expect("empty plan is valid");
        let destination = InstallPath::new("packages/game.pkg").expect("valid path");
        let change = StagedChange {
            destination,
            staged_path: InstallPath::new("output/game.pkg").expect("valid path"),
            new_digest: Digest::new([1; 32]),
            original_digest: Some(Digest::new([0; 32])),
        };
        let build = StagedBuild {
            plan_id: plan.id(),
            staging_root: PathBuf::from("staging"),
            changes: vec![change.clone(), change],
        };

        assert!(matches!(
            build.validate_for(&plan),
            Err(StagedBuildError::DuplicateDestination(_))
        ));
    }
}
