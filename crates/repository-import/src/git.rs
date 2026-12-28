//! Downloads public repositories.

use git2::build::{CloneLocal, RepoBuilder};
use git2::{AutotagOption, FetchOptions, ProxyOptions, RemoteCallbacks, RemoteRedirect};
use std::cell::Cell;
use std::fs;
use std::path::Path;
use tempfile::Builder as TempBuilder;

use crate::address::review_repository_url;
use crate::error::ImportError;
use crate::limits::{MAX_OBJECTS, MAX_RECEIVED_BYTES};
use crate::prepared::{ImportProgress, PreparedRepository, RepositoryImport};
use crate::review::prepare_checkout;

/// Downloads a public repository and turns its `mod.yml` into a package.
pub fn import_repository(
    input: &str,
    staging_dir: &Path,
    packages_dir: &Path,
) -> Result<RepositoryImport, ImportError> {
    inspect_repository(input, staging_dir)?.finish(packages_dir, None)
}

/// Downloads a repository and describes it. The import continues from here.
pub fn inspect_repository(
    input: &str,
    staging_dir: &Path,
) -> Result<PreparedRepository, ImportError> {
    inspect_repository_with_progress(input, staging_dir, &|_, _, _| {})
}

pub fn inspect_repository_with_progress(
    input: &str,
    staging_dir: &Path,
    progress: ImportProgress<'_>,
) -> Result<PreparedRepository, ImportError> {
    progress("connecting", 0, None);
    let url = review_repository_url(input)?;
    fs::create_dir_all(staging_dir)?;
    let checkout = TempBuilder::new()
        .prefix("repository-")
        .tempdir_in(staging_dir)?;

    let limit_exceeded = Cell::new(false);
    let mut callbacks = RemoteCallbacks::new();
    callbacks.transfer_progress(|stats| {
        let (stage, completed, total) = transfer_step(
            stats.received_bytes() as u64,
            (
                stats.received_objects() as u64,
                stats.total_objects() as u64,
            ),
            (stats.indexed_deltas() as u64, stats.total_deltas() as u64),
        );
        progress(stage, completed, total);
        let within_limits =
            stats.received_bytes() <= MAX_RECEIVED_BYTES && stats.total_objects() <= MAX_OBJECTS;
        limit_exceeded.set(!within_limits);
        within_limits
    });
    let mut fetch = FetchOptions::new();
    fetch
        .remote_callbacks(callbacks)
        .proxy_options(ProxyOptions::new())
        .depth(1)
        .download_tags(AutotagOption::None)
        .follow_redirects(RemoteRedirect::None);
    let mut checkout_progress = git2::build::CheckoutBuilder::new();
    checkout_progress
        .progress(|_, current, total| progress("checkout", current as u64, Some(total as u64)));
    let cloned = RepoBuilder::new()
        .with_checkout(checkout_progress)
        .clone_local(CloneLocal::None)
        .fetch_options(fetch)
        .clone(url.as_str(), checkout.path());
    if limit_exceeded.get() {
        return Err(ImportError::TooLarge);
    }
    let repository = cloned.map_err(friendly_git_error)?;
    let commit = repository.head()?.peel_to_commit()?.id().to_string();
    if checkout.path().join(".gitmodules").exists() {
        return Err(ImportError::Submodules);
    }
    prepare_checkout(checkout, url, commit, progress)
}

/// Git says how many objects are coming, but not their size. The total of the
/// `receiving` stage is an estimate from the objects received until now.
pub(crate) fn transfer_step(
    received_bytes: u64,
    (received, objects): (u64, u64),
    (applied, deltas): (u64, u64),
) -> (&'static str, u64, Option<u64>) {
    if received > 0 && received == objects && deltas > 0 {
        return ("extracting", applied, Some(deltas));
    }
    let estimate = u128::from(received_bytes) * u128::from(objects);
    let total = estimate
        .checked_div(u128::from(received))
        .and_then(|total| u64::try_from(total).ok());
    ("receiving", received_bytes, total)
}

pub(crate) fn friendly_git_error(error: git2::Error) -> ImportError {
    if matches!(
        error.code(),
        git2::ErrorCode::Auth | git2::ErrorCode::NotFound
    ) || ["status code: 401", "status code: 403", "status code: 404"]
        .iter()
        .any(|status| error.message().contains(status))
    {
        ImportError::RepositoryUnavailable
    } else {
        ImportError::Git(error)
    }
}
