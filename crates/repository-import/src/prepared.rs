//! A reviewed repository, ready to become a package.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use url::Url;

use crate::error::ImportError;
use crate::files::read_repository_file;
use crate::package::translate_checkout;
use crate::review::RepositoryReview;
use crate::script_review::MAX_SCRIPT_BYTES;

/// The package made from a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryImport {
    pub package_path: PathBuf,
    pub commit: String,
    pub package_sha256: String,
    pub package_size: u64,
    pub reused: bool,
}

/// A downloaded repository that waits for the user to accept it.
pub struct PreparedRepository {
    pub(super) checkout: TempDir,
    pub(super) url: Url,
    pub(super) commit: String,
    pub(super) review: RepositoryReview,
}

/// The same, in a folder that another process deletes. It must not come from the
/// interface.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetachedRepository {
    pub checkout: PathBuf,
    pub url: String,
    pub commit: String,
    pub review: RepositoryReview,
}

/// Receives the stage, what is done and the total, when it is known.
pub type ImportProgress<'a> = &'a dyn Fn(&str, u64, Option<u64>);

impl DetachedRepository {
    /// The contents of a script, which must be the same as in the review.
    pub fn reviewed_script(&self, index: usize) -> Result<Vec<u8>, ImportError> {
        let script = self
            .review
            .scripts
            .get(index)
            .ok_or(ImportError::TooLarge)?;
        let bytes = read_repository_file(&self.checkout, &script.source, MAX_SCRIPT_BYTES)?;
        let digest = format!("{:x}", Sha256::digest(&bytes));
        if script.sha256.as_deref() != Some(digest.as_str()) {
            return Err(ImportError::Manifest(
                "el script cambió después de la revisión".into(),
            ));
        }
        Ok(bytes)
    }

    pub fn finish(
        &self,
        output: &Path,
        selected_game: Option<&str>,
        progress: ImportProgress<'_>,
    ) -> Result<RepositoryImport, ImportError> {
        fs::create_dir_all(output)?;
        let url =
            Url::parse(&self.url).map_err(|error| ImportError::InvalidUrl(error.to_string()))?;
        translate_checkout(
            &self.checkout,
            &url,
            &self.commit,
            output,
            selected_game,
            progress,
        )
    }
}

impl PreparedRepository {
    /// The caller must delete the folder of the repository.
    pub fn detach(self) -> DetachedRepository {
        DetachedRepository {
            checkout: self.checkout.keep(),
            url: self.url.to_string(),
            commit: self.commit,
            review: self.review,
        }
    }

    pub fn review(&self) -> &RepositoryReview {
        &self.review
    }

    pub fn finish(
        &self,
        packages_dir: &Path,
        selected_game: Option<&str>,
    ) -> Result<RepositoryImport, ImportError> {
        fs::create_dir_all(packages_dir)?;
        translate_checkout(
            self.checkout.path(),
            &self.url,
            &self.commit,
            packages_dir,
            selected_game,
            &|_, _, _| {},
        )
    }
}
