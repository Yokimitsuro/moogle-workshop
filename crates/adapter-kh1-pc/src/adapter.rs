//! Opens one installed game and reads its files.

use moogle_domain::{AssetTarget, Digest, InstallationId, PatchPlan};
use moogle_formats_pc_package::{Bundle, Index, MAX_PAYLOAD};
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::games::{GAME, KH1_PACKAGES, LANGUAGES, PC_15_PRODUCT, SHARED_THEATER_PACKAGE};
use crate::io;
use crate::pair::{
    DecodedAssetSummary, Pair, PairSummary, bundles_for_route, copy_decoded_route, file_exists,
    route_decoded_size,
};
use crate::progress::{BuildEvent, Observer, check};
use crate::routes::RouteTarget;

/// Reads original assets of the game. It cannot write.
pub trait OriginalAssetProvider: Sync {
    fn original_asset_size(&self, source: &AssetTarget) -> Result<u64>;

    fn read_original_asset(
        &self,
        source: &AssetTarget,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<u8>>;
}

pub struct Kh1PcAdapter {
    pub(super) game: &'static str,
    pub(super) root: PathBuf,
    pub(super) id: InstallationId,
    pub(super) executable: PathBuf,
    pub(super) executable_digest: Digest,
    pub(super) pairs: Vec<Pair>,
    fingerprint: String,
}

impl Kh1PcAdapter {
    pub(super) fn resolve_original_target(
        &self,
        source: &AssetTarget,
    ) -> Result<(usize, usize, RouteTarget, Bundle)> {
        let (path, partition) = match source {
            AssetTarget::Path(path) => (path, None),
            AssetTarget::PartitionedPath { partition, path } => (path, Some(partition)),
            AssetTarget::Opaque { .. } => {
                return Err(Error::Unsupported("opaque original source".into()));
            }
        };
        let raw = path.as_str();
        let (base, target) = if let Some((base, name)) = raw
            .strip_prefix("remastered/")
            .and_then(|value| value.rsplit_once('/'))
        {
            if name.is_empty() {
                return Err(Error::Unsupported(path.to_string()));
            }
            (base, RouteTarget::Section(name.to_owned()))
        } else {
            if raw.starts_with("scripts/")
                || raw.starts_with("dll/")
                || raw.eq_ignore_ascii_case("DBGHELP.dll")
                || raw.eq_ignore_ascii_case("LuaBackend.toml")
            {
                return Err(Error::Unsupported(path.to_string()));
            }
            (raw, RouteTarget::Base)
        };
        if base.is_empty() || !base.is_ascii() {
            return Err(Error::Unsupported(path.to_string()));
        }
        let found = self
            .pairs
            .iter()
            .enumerate()
            .filter(|(_, pair)| pair.selected(partition.map(|partition| partition.as_str())))
            .filter_map(|(pair, value)| value.index.find(base).map(|bundle| (pair, bundle)))
            .collect::<Vec<_>>();
        let [(pair, bundle)] = found.as_slice() else {
            return Err(Error::Missing(path.to_string()));
        };
        let data = bundles_for_route(&self.root, &self.pairs[*pair], *bundle)?;
        let size = route_decoded_size(&data, &target)?;
        if size > MAX_PAYLOAD {
            return Err(Error::Unsupported(format!("original source: {path}")));
        }
        Ok((*pair, *bundle, target, data))
    }

    pub(super) fn original_decoded_size(&self, source: &AssetTarget) -> Result<u64> {
        let (_, _, target, bundle) = self.resolve_original_target(source)?;
        route_decoded_size(&bundle, &target)
    }

    pub(super) fn read_original_asset(
        &self,
        source: &AssetTarget,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<u8>> {
        let (pair, _, target, bundle) = self.resolve_original_target(source)?;
        let size = route_decoded_size(&bundle, &target)?;
        let mut bytes = Vec::with_capacity(
            usize::try_from(size).map_err(|_| Error::Invalid("original source size"))?,
        );
        let package = io::file(&self.root, &self.pairs[pair].pkg)?;
        copy_decoded_route(
            &bundle,
            &target,
            &mut File::open(package)?,
            &mut bytes,
            "reading-original-source",
            observer,
        )?;
        Ok(bytes)
    }

    /// Checks KH1's individual executable and the five explicit-language HEDs.
    /// The supplied identity must be persisted by the calling application.
    pub fn open(
        root: &Path,
        language: &str,
        id: InstallationId,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Self::open_spec(
            root,
            language,
            id,
            PC_15_PRODUCT,
            GAME,
            &KH1_PACKAGES,
            observer,
        )
    }

    pub(super) fn open_spec(
        root: &Path,
        language: &str,
        id: InstallationId,
        product: &'static str,
        game: &'static str,
        packages: &[&str],
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        if !LANGUAGES.contains(&language) {
            return Err(Error::Invalid("unsupported package language directory"));
        }
        let root = io::root(root)?;
        let executable = moogle_installation_pc::validate_game_executable(product, game, &root)
            .map_err(Error::Executable)?;
        let executable = io::file(
            &root,
            executable
                .strip_prefix(&root)
                .map_err(|_| Error::Invalid("executable outside root"))?,
        )?;
        let executable_digest = io::hash(&executable, observer)?;
        let mut fingerprint = Sha256::new();
        fingerprint.update(executable_digest.as_bytes());
        fingerprint.update(language.as_bytes());
        let mut package_specs = packages
            .iter()
            .map(|name| (*name, true))
            .collect::<Vec<_>>();
        if product == PC_15_PRODUCT {
            let hed = root.join(format!("Image/{language}/{SHARED_THEATER_PACKAGE}.hed"));
            let pkg = root.join(format!("Image/{language}/{SHARED_THEATER_PACKAGE}.pkg"));
            match (file_exists(&hed)?, file_exists(&pkg)?) {
                (true, true) => package_specs.push((SHARED_THEATER_PACKAGE, false)),
                (false, false) => {}
                _ => {
                    return Err(Error::Missing(format!(
                        "incomplete storage partition {SHARED_THEATER_PACKAGE}"
                    )));
                }
            }
        }
        let mut pairs = Vec::new();
        for (name, implicit) in &package_specs {
            check(
                observer,
                "reading-index",
                pairs.len() as u64,
                package_specs.len() as u64,
            )?;
            let hed = PathBuf::from(format!("Image/{language}/{name}.hed"));
            let pkg = PathBuf::from(format!("Image/{language}/{name}.pkg"));
            let hed_path = io::file(&root, &hed)?;
            let pkg_path = io::file(&root, &pkg)?;
            let pkg_size = std::fs::metadata(&pkg_path)?.len();
            let index = Index::read(&mut File::open(&hed_path)?, pkg_size)?;
            let hed_digest = io::hash(&hed_path, observer)?;
            fingerprint.update(name.as_bytes());
            fingerprint.update(hed_digest.as_bytes());
            fingerprint.update(pkg_size.to_le_bytes());
            pairs.push(Pair {
                hed,
                pkg,
                index,
                hed_digest,
                implicit: *implicit,
            });
        }
        Ok(Self {
            game,
            root,
            id,
            executable,
            executable_digest,
            pairs,
            fingerprint: format!(
                "{game}-pc-observed-{}",
                Digest::new(fingerprint.finalize().into())
            ),
        })
    }

    pub fn installation_id(&self) -> InstallationId {
        self.id
    }

    /// Observed layout fingerprint, NOT a supported-build certification.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    pub fn packages(&self) -> Vec<PairSummary> {
        self.pairs
            .iter()
            .map(|p| PairSummary {
                path: p.pkg.clone(),
                bundles: p.index.entries().len(),
                package_bytes: p.index.package_size(),
            })
            .collect()
    }

    /// Reads one original asset's remastered directory, without reading payloads.
    pub fn inspect_asset(&self, base_path: &str) -> Result<Bundle> {
        let found: Vec<_> = self
            .pairs
            .iter()
            .filter(|pair| pair.implicit)
            .filter_map(|p| p.index.find(base_path).map(|i| (p, i)))
            .collect();
        let [(pair, position)] = found.as_slice() else {
            return Err(Error::Missing(base_path.to_owned()));
        };
        let path = io::file(&self.root, &pair.pkg)?;
        Ok(Bundle::read(
            &mut File::open(path)?,
            &pair.index.entries()[*position],
        )?)
    }

    /// Decodes one base asset into an I/O sink and returns only its bounded
    /// metadata and SHA-256. The installation remains read-only.
    pub fn inspect_decoded_asset(
        &self,
        base_path: &str,
        observer: &mut Observer<'_>,
    ) -> Result<DecodedAssetSummary> {
        let found: Vec<_> = self
            .pairs
            .iter()
            .filter(|pair| pair.implicit)
            .filter_map(|pair| pair.index.find(base_path).map(|position| (pair, position)))
            .collect();
        let [(pair, position)] = found.as_slice() else {
            return Err(Error::Missing(base_path.to_owned()));
        };
        let path = io::file(&self.root, &pair.pkg)?;
        let mut package = File::open(path)?;
        let bundle = Bundle::read(&mut package, &pair.index.entries()[*position])?;
        let mut control = |completed, total| {
            observer(BuildEvent {
                phase: "decoding-asset",
                completed,
                total,
            })
        };
        let sha256 = bundle.copy_decoded_base(&mut package, &mut std::io::sink(), &mut control)?;
        Ok(DecodedAssetSummary {
            decoded_bytes: bundle.base_decoded_size(),
            storage_code: bundle.base_storage_code(),
            sha256: Digest::new(sha256),
        })
    }

    /// Identity of the observed executable, independent of patched asset containers.
    pub fn executable_digest(&self) -> Digest {
        self.executable_digest
    }

    /// Checks the entire plan before a previous profile is restored. No writes.
    pub fn validate_plan(&self, plan: &PatchPlan, observer: &mut Observer<'_>) -> Result<()> {
        self.routes(plan, observer).map(|_| ())
    }

    pub(super) fn revalidate(&self, observer: &mut Observer<'_>) -> Result<()> {
        if io::hash(&self.executable, observer)? != self.executable_digest {
            return Err(Error::Changed);
        }
        for pair in &self.pairs {
            let hed = io::file(&self.root, &pair.hed)?;
            let pkg = io::file(&self.root, &pair.pkg)?;
            if io::hash(&hed, observer)? != pair.hed_digest
                || std::fs::metadata(pkg)?.len() != pair.index.package_size()
            {
                return Err(Error::Changed);
            }
        }
        Ok(())
    }
}

impl OriginalAssetProvider for Kh1PcAdapter {
    fn original_asset_size(&self, source: &AssetTarget) -> Result<u64> {
        self.original_decoded_size(source)
    }

    fn read_original_asset(
        &self,
        source: &AssetTarget,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<u8>> {
        Kh1PcAdapter::read_original_asset(self, source, observer)
    }
}
