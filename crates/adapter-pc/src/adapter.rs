//! Opens one installed game and reads its files.

use moogle_adapter_api::{BuildEvent, Observer};
use moogle_domain::{AssetTarget, Digest, InstallationId, PatchPlan};
use moogle_formats_pc_package::{Bundle, Index, MAX_PAYLOAD};
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::games::{Game, THEATER_PACKAGE};
use crate::pair::{
    DecodedAssetSummary, Pair, PairSummary, bundles_for_route, copy_decoded_route, file_exists,
    route_decoded_size,
};
use crate::progress::check;
use crate::routes::{RouteTarget, split_remastered};
use crate::{games, io};

/// Reads original assets of the game. It cannot write.
pub trait OriginalAssetProvider: Sync {
    fn original_asset_size(&self, source: &AssetTarget) -> Result<u64>;

    fn read_original_asset(
        &self,
        source: &AssetTarget,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<u8>>;
}

pub struct PcAdapter {
    pub(super) game: &'static str,
    pub(super) root: PathBuf,
    pub(super) id: InstallationId,
    pub(super) executable: PathBuf,
    pub(super) executable_digest: Digest,
    pub(super) pairs: Vec<Pair>,
    language: String,
    fingerprint: String,
}

impl PcAdapter {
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
        let (base, target) = if let Some((base, name)) = split_remastered(raw) {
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

    /// Checks the program of the game and reads the lists of its packages. The application
    /// keeps `id`, which is always the same for this folder.
    pub fn open(
        game: &str,
        root: &Path,
        id: InstallationId,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let game = games::find(game).ok_or(Error::UnknownGame)?;
        let root = io::root(root)?;
        let language = game.language(&root);
        let executable =
            moogle_installation_pc::validate_game_executable(game.product, game.id, &root)
                .map_err(Error::Executable)?;
        let executable = executable
            .strip_prefix(&root)
            .map_err(|_| Error::Invalid("executable outside root"))?;
        let executable = io::file(&root, executable)?;
        let executable_digest = io::hash(&executable, observer)?;
        let mut fingerprint = Sha256::new();
        fingerprint.update(executable_digest.as_bytes());
        fingerprint.update(language.as_bytes());
        let names = package_names(game, &root, &language)?;
        let mut pairs = Vec::with_capacity(names.len());
        for name in &names {
            let done = pairs.len() as u64;
            check(observer, "reading-index", done, names.len() as u64)?;
            let pair = open_pair(&root, &language, name, observer)?;
            fingerprint.update(name.as_bytes());
            fingerprint.update(pair.hed_digest.as_bytes());
            fingerprint.update(pair.index.package_size().to_le_bytes());
            pairs.push(pair);
        }
        let fingerprint = Digest::new(fingerprint.finalize().into());
        Ok(Self {
            game: game.id,
            root,
            id,
            executable,
            executable_digest,
            pairs,
            language,
            fingerprint: format!("{}-pc-observed-{fingerprint}", game.id),
        })
    }

    /// The folder of its packages, such as `dt`. Each store and country has its own.
    pub fn language(&self) -> &str {
        &self.language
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

impl OriginalAssetProvider for PcAdapter {
    fn original_asset_size(&self, source: &AssetTarget) -> Result<u64> {
        self.original_decoded_size(source)
    }

    fn read_original_asset(
        &self,
        source: &AssetTarget,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<u8>> {
        PcAdapter::read_original_asset(self, source, observer)
    }
}

/// The packages of a game. The videos of the collection are optional.
fn package_names(game: &Game, root: &Path, language: &str) -> Result<Vec<&'static str>> {
    let mut names = game.packages.to_vec();
    if !game.has_theater {
        return Ok(names);
    }
    let folder = root.join(format!("Image/{language}"));
    let hed = file_exists(&folder.join(format!("{THEATER_PACKAGE}.hed")))?;
    let pkg = file_exists(&folder.join(format!("{THEATER_PACKAGE}.pkg")))?;
    if hed != pkg {
        return Err(Error::Missing(format!(
            "incomplete storage partition {THEATER_PACKAGE}"
        )));
    }
    if hed {
        names.push(THEATER_PACKAGE);
    }
    Ok(names)
}

fn open_pair(root: &Path, language: &str, name: &str, observer: &mut Observer<'_>) -> Result<Pair> {
    let hed = PathBuf::from(format!("Image/{language}/{name}.hed"));
    let pkg = PathBuf::from(format!("Image/{language}/{name}.pkg"));
    let hed_path = io::file(root, &hed)?;
    let pkg_size = std::fs::metadata(io::file(root, &pkg)?)?.len();
    Ok(Pair {
        index: Index::read(&mut File::open(&hed_path)?, pkg_size)?,
        hed_digest: io::hash(&hed_path, observer)?,
        implicit: name != THEATER_PACKAGE,
        hed,
        pkg,
    })
}
