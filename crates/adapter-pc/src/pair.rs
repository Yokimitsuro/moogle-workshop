//! One HED/PKG pair: the index of a package and the package.

use moogle_adapter_api::{BuildEvent, Observer};
use moogle_domain::Digest;
use moogle_formats_pc_package::{Bundle, Index};
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::io;
use crate::routes::RouteTarget;

pub(crate) struct Pair {
    pub(super) hed: PathBuf,
    pub(super) pkg: PathBuf,
    pub(super) index: Index,
    pub(super) hed_digest: Digest,
    pub(super) implicit: bool,
}

impl Pair {
    pub(super) fn matches_partition(&self, partition: &str) -> bool {
        self.pkg
            .file_stem()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(partition))
    }

    pub(super) fn selected(&self, partition: Option<&str>) -> bool {
        partition.map_or(self.implicit, |partition| self.matches_partition(partition))
    }
}

pub(crate) fn file_exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

#[derive(Debug, Clone)]
pub struct PairSummary {
    pub path: PathBuf,
    pub bundles: usize,
    pub package_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedAssetSummary {
    pub decoded_bytes: u64,
    pub storage_code: i32,
    pub sha256: Digest,
}

pub(crate) fn bundles_for_route(root: &Path, pair: &Pair, bundle: usize) -> Result<Bundle> {
    let mut pkg = File::open(io::file(root, &pair.pkg)?)?;
    Bundle::read(&mut pkg, &pair.index.entries()[bundle]).map_err(Into::into)
}

pub(crate) fn route_decoded_size(bundle: &Bundle, target: &RouteTarget) -> Result<u64> {
    match target {
        RouteTarget::Base => Ok(bundle.base_decoded_size()),
        RouteTarget::Section(name) => bundle
            .sections
            .iter()
            .find(|section| section.name == *name)
            .map(|section| u64::from(section.decoded_size))
            .ok_or_else(|| Error::Missing(name.clone())),
    }
}

pub(crate) fn copy_decoded_route(
    bundle: &Bundle,
    target: &RouteTarget,
    input: &mut (impl Read + Seek),
    output: &mut impl Write,
    phase: &'static str,
    observer: &mut Observer<'_>,
) -> Result<[u8; 32]> {
    let mut control = |completed, total| {
        observer(BuildEvent {
            phase,
            completed,
            total,
        })
    };
    match target {
        RouteTarget::Base => bundle
            .copy_decoded_base(input, output, &mut control)
            .map_err(Into::into),
        RouteTarget::Section(name) => bundle
            .copy_decoded_section(input, name, output, &mut control)
            .map_err(Into::into),
    }
}
