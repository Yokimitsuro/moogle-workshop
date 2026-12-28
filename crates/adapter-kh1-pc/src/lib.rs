//! Experimental PC HD remastered replacement adapters. No game extraction.
mod io;
#[cfg(windows)]
pub mod lua;
pub mod lua_backend;
use moogle_adapter_api::ContentProvider;
use moogle_domain::{
    ArchiveEntryAction, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe, AssetTarget,
    ContentRef, Digest, InstallPath, InstallationId, ListPatchKind, MessageLanguage,
    MessagePatchKind, PatchAction, PatchPlan, TransactionId,
};
use moogle_formats_bar::{
    BarError, MotionsetType, Replacement as BarReplacement, Selector as BarSelector,
    create_to_new_file as create_bar_to_new_file, read_entry_bounded,
};
use moogle_formats_pc_package::{
    BaseReplacement, Bundle, Index, MAX_PAYLOAD, Replacement, rebuild_with_base,
};
use moogle_transaction::{
    FileInstaller, InstallControl, InstallError, InstallEvent, StagedBuild, StagedChange,
};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use thiserror::Error;

pub const GAME: &str = "kh1-final-mix";
pub const RECOM_GAME: &str = "kh-re-chain-of-memories";
pub const KH2_GAME: &str = "kh2-final-mix";
pub const BBS_GAME: &str = "kh-birth-by-sleep-final-mix";
pub const DDD_GAME: &str = "kh-dream-drop-distance-hd";
pub const EDITION: &str = "pc-hd-1.5-2.5";
pub const DDD_EDITION: &str = "pc-hd-2.8";
const PC_15_PRODUCT: &str = "kh-1.5-2.5";
const PC_28_PRODUCT: &str = "kh-2.8";
const KH1_PACKAGES: [&str; 5] = [
    "kh1_first",
    "kh1_second",
    "kh1_third",
    "kh1_fourth",
    "kh1_fifth",
];
const RECOM_PACKAGES: [&str; 1] = ["Recom"];
const KH2_PACKAGES: [&str; 6] = [
    "kh2_first",
    "kh2_second",
    "kh2_third",
    "kh2_fourth",
    "kh2_fifth",
    "kh2_sixth",
];
const BBS_PACKAGES: [&str; 4] = ["bbs_first", "bbs_second", "bbs_third", "bbs_fourth"];
const DDD_PACKAGES: [&str; 4] = ["kh3d_first", "kh3d_second", "kh3d_third", "kh3d_fourth"];
const SHARED_THEATER_PACKAGE: &str = "Theater";
// Explicit data directory, not the UI language. Never guess one from the host locale.
const LANGUAGES: [&str; 7] = ["dt", "en", "fr", "gr", "it", "jp", "sp"];
const MAX_ARCHIVE_RECIPE_PAYLOAD: u64 = 64 * 1024 * 1024;
const MAX_ARCHIVE_RECIPE_DEPTH: usize = 16;
const MAX_ARCHIVE_RECIPE_ENTRIES: usize = 65_536;
const MAX_NESTED_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum Error {
    #[error("PC HD adapter I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Format(#[from] moogle_formats_pc_package::PackageError),
    #[error(transparent)]
    Archive(#[from] moogle_formats_bar::BarError),
    #[error(transparent)]
    BbsArc(#[from] moogle_formats_bbs_arc::ArcError),
    #[error(transparent)]
    ArdResource(#[from] moogle_formats_kh1_ard::ArdResourceError),
    #[error(transparent)]
    ListPatch(#[from] moogle_formats_kh2_list::ListPatchError),
    #[error(transparent)]
    MessagePatch(#[from] moogle_formats_kh2_message::MessagePatchError),
    #[error("message patch '{path}' failed: {source}")]
    MessagePatchAt {
        path: String,
        source: moogle_formats_kh2_message::MessagePatchError,
    },
    #[error(transparent)]
    SpawnPoint(#[from] moogle_formats_kh2_spawnpoint::SpawnPointError),
    #[error("spawnpoint '{path}' failed: {source}")]
    SpawnPointAt {
        path: String,
        source: moogle_formats_kh2_spawnpoint::SpawnPointError,
    },
    #[error(transparent)]
    AreaDataScript(#[from] moogle_formats_kh2_areascript::AreaScriptError),
    #[error(transparent)]
    Image(#[from] moogle_formats_kh2_image::ImageError),
    #[error(transparent)]
    Content(#[from] moogle_adapter_api::AdapterError),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error("PC HD adapter: {0}")]
    Invalid(&'static str),
    #[error("game executable validation failed: {0}")]
    Executable(String),
    #[error("Lua runtime: {0}")]
    Runtime(String),
    #[error("game installation or staged content changed")]
    Changed,
    #[error(
        "PC HD target not supported: {0}. Only complete existing base assets and existing remastered sections can be replaced; scripts and native binaries are not applied."
    )]
    Unsupported(String),
    #[error("PC HD target is missing or ambiguous: {0}")]
    Missing(String),
    #[error("PC HD staging cancelled")]
    Cancelled,
    #[error("not enough staging space: need {required} bytes; available {available}")]
    Space { required: u64, available: u64 },
}
type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub struct BuildEvent {
    pub phase: &'static str,
    pub completed: u64,
    pub total: u64,
}
pub type Observer<'a> = dyn FnMut(BuildEvent) -> bool + 'a;

/// Read-only access to decoded assets from a validated PC HD installation.
///
/// This is intentionally narrower than the adapter itself so runtime overlay
/// preparation can consume original resources without gaining write access to
/// the game directory.
pub trait OriginalAssetProvider: Sync {
    fn original_asset_size(&self, source: &AssetTarget) -> Result<u64>;

    fn read_original_asset(
        &self,
        source: &AssetTarget,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<u8>>;
}

struct Pair {
    hed: PathBuf,
    pkg: PathBuf,
    index: Index,
    hed_digest: Digest,
    implicit: bool,
}

impl Pair {
    fn matches_partition(&self, partition: &str) -> bool {
        self.pkg
            .file_stem()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(partition))
    }

    fn selected(&self, partition: Option<&str>) -> bool {
        partition.map_or(self.implicit, |partition| self.matches_partition(partition))
    }
}

fn file_exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub struct Kh1PcAdapter {
    game: &'static str,
    root: PathBuf,
    id: InstallationId,
    executable: PathBuf,
    executable_digest: Digest,
    pairs: Vec<Pair>,
    fingerprint: String,
}

pub struct RecomPcAdapter(Kh1PcAdapter);
pub struct Kh2PcAdapter(Kh1PcAdapter);
pub struct BbsPcAdapter(Kh1PcAdapter);
pub struct DddPcAdapter(Kh1PcAdapter);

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

struct Route {
    pair: usize,
    bundle: usize,
    target: RouteTarget,
    action: RouteAction,
}
#[derive(Clone)]
enum RouteAction {
    Replace(ContentRef),
    CopyOriginal(AssetTarget),
    ListPatch {
        kind: ListPatchKind,
        patches: Vec<ContentRef>,
    },
    Transform(ArchiveRecipe),
}

fn merge_archive_recipes(lower: &mut ArchiveRecipe, higher: &ArchiveRecipe) {
    if lower.format != higher.format {
        if is_bar_format(lower.format) && is_bar_format(higher.format) {
            if lower.format == ArchiveFormat::BarV1 {
                lower.format = higher.format;
            }
        } else {
            *lower = higher.clone();
            return;
        }
    }
    for higher_entry in &higher.entries {
        if let Some(lower_entry) = lower
            .entries
            .iter_mut()
            .find(|entry| entry.selector == higher_entry.selector)
        {
            match (&mut lower_entry.action, &higher_entry.action) {
                (
                    ArchiveEntryAction::ListPatch {
                        kind: lower_kind,
                        patches: lower_patches,
                    },
                    ArchiveEntryAction::ListPatch {
                        kind: higher_kind,
                        patches: higher_patches,
                    },
                ) if lower_kind == higher_kind => {
                    lower_patches.extend(higher_patches.iter().cloned());
                }
                (
                    ArchiveEntryAction::MessagePatch {
                        kind: lower_kind,
                        patches: lower_patches,
                    },
                    ArchiveEntryAction::MessagePatch {
                        kind: higher_kind,
                        patches: higher_patches,
                    },
                ) if lower_kind == higher_kind => {
                    lower_patches.extend(higher_patches.iter().cloned());
                }
                (
                    ArchiveEntryAction::AreaDataScript {
                        sources: lower_sources,
                    },
                    ArchiveEntryAction::AreaDataScript {
                        sources: higher_sources,
                    },
                ) => {
                    lower_sources.extend(higher_sources.iter().cloned());
                }
                (
                    ArchiveEntryAction::Transform(lower_nested),
                    ArchiveEntryAction::Transform(higher_nested),
                ) => merge_archive_recipes(lower_nested, higher_nested),
                _ => *lower_entry = higher_entry.clone(),
            }
        } else {
            lower.entries.push(higher_entry.clone());
        }
    }
}

fn is_bar_format(format: ArchiveFormat) -> bool {
    matches!(
        format,
        ArchiveFormat::BarV1 | ArchiveFormat::BarV1Player | ArchiveFormat::BarV1Raw
    )
}

fn bar_motionset(format: ArchiveFormat) -> Option<MotionsetType> {
    match format {
        ArchiveFormat::BarV1 => Some(MotionsetType::Default),
        ArchiveFormat::BarV1Player => Some(MotionsetType::Player),
        ArchiveFormat::BarV1Raw => Some(MotionsetType::Raw),
        ArchiveFormat::Imgz | ArchiveFormat::BbsArc => None,
    }
}

fn archive_action_can_create_missing(action: &ArchiveEntryAction) -> bool {
    match action {
        ArchiveEntryAction::Replace(_)
        | ArchiveEntryAction::CopyOriginal(_)
        | ArchiveEntryAction::SpawnPoint { .. } => true,
        ArchiveEntryAction::Transform(recipe) => archive_recipe_can_create(recipe),
        ArchiveEntryAction::ListPatch { .. }
        | ArchiveEntryAction::MessagePatch { .. }
        | ArchiveEntryAction::AreaDataScript { .. } => false,
    }
}

fn archive_recipe_can_create(recipe: &ArchiveRecipe) -> bool {
    is_bar_format(recipe.format)
        && !recipe.entries.is_empty()
        && recipe.entries.iter().all(|entry| {
            matches!(entry.selector, ArchiveEntrySelector::Named { .. })
                && archive_action_can_create_missing(&entry.action)
        })
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum RouteTarget {
    Base,
    Section(String),
}
struct PairValidation {
    hed: InstallPath,
    pkg: InstallPath,
    index: Index,
    affected: Vec<usize>,
}

/// Owns temporary staged files; drop removes only this newly allocated workspace.
/// The transaction engine makes its own durable copy before any installed write.
pub struct PreparedPcHdBuild {
    game: &'static str,
    _temporary: TempDir,
    root: PathBuf,
    plan: PatchPlan,
    build: StagedBuild,
    pairs: Vec<PairValidation>,
    executable: PathBuf,
    executable_digest: Digest,
    lua_review: Option<lua_backend::LoaderState>,
}

pub type PreparedKh1Build = PreparedPcHdBuild;

impl Kh1PcAdapter {
    fn resolve_original_target(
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

    fn original_decoded_size(&self, source: &AssetTarget) -> Result<u64> {
        let (_, _, target, bundle) = self.resolve_original_target(source)?;
        route_decoded_size(&bundle, &target)
    }

    fn read_original_asset(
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

    fn open_spec(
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

    fn routes(&self, plan: &PatchPlan, observer: &mut Observer<'_>) -> Result<Vec<Route>> {
        if plan.installation() != self.id {
            return Err(Error::Invalid("plan belongs to a different installation"));
        }
        if plan.operations().len() > 50_000 {
            return Err(Error::Invalid("operation count"));
        }
        fn collect_recipe_sources(recipe: &ArchiveRecipe, output: &mut BTreeSet<AssetTarget>) {
            for entry in &recipe.entries {
                match &entry.action {
                    ArchiveEntryAction::CopyOriginal(source) => {
                        output.insert(source.clone());
                    }
                    ArchiveEntryAction::Transform(recipe) => collect_recipe_sources(recipe, output),
                    _ => {}
                }
            }
        }
        let mut original_sources = BTreeSet::new();
        for operation in plan.operations() {
            match &operation.action {
                PatchAction::CopyOriginal(source) => {
                    original_sources.insert(source.clone());
                }
                PatchAction::Transform(recipe) => {
                    collect_recipe_sources(recipe, &mut original_sources);
                }
                _ => {}
            }
        }
        for source in &original_sources {
            self.resolve_original_target(source)?;
        }
        let mut routes: BTreeMap<(usize, usize, RouteTarget), Route> = BTreeMap::new();
        let mut bundles = BTreeMap::new();
        let mut section_count = 0usize;
        for (i, operation) in plan.operations().iter().enumerate() {
            check(
                observer,
                "resolving-targets",
                i as u64,
                plan.operations().len() as u64,
            )?;
            let (path, partition) = match &operation.target {
                AssetTarget::Path(path) => (path, None),
                AssetTarget::PartitionedPath { partition, path } => (path, Some(partition)),
                AssetTarget::Opaque { .. } => {
                    return Err(Error::Unsupported("opaque target".into()));
                }
            };
            let action = match &operation.action {
                PatchAction::Replace(content) => RouteAction::Replace(content.clone()),
                PatchAction::CopyOriginal(source) => RouteAction::CopyOriginal(source.clone()),
                PatchAction::ListPatch { kind, patches } => RouteAction::ListPatch {
                    kind: *kind,
                    patches: patches.clone(),
                },
                PatchAction::Transform(recipe) => RouteAction::Transform(recipe.clone()),
                _ => return Err(Error::Unsupported(path.to_string())),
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
            match &action {
                RouteAction::Replace(content) if content.size > MAX_PAYLOAD => {
                    return Err(Error::Unsupported(path.to_string()));
                }
                RouteAction::Transform(recipe) => {
                    validate_archive_recipe(recipe, base, self.game)?;
                }
                RouteAction::ListPatch { kind, patches } => {
                    validate_root_list_patch(self.game, raw, &target, kind, patches)?;
                }
                RouteAction::Replace(_) => {}
                RouteAction::CopyOriginal(_) => {}
            }
            if let Some(partition) = partition
                && !self
                    .pairs
                    .iter()
                    .any(|pair| pair.matches_partition(partition.as_str()))
            {
                return Err(Error::Unsupported(format!(
                    "storage partition {partition} for {}",
                    self.game
                )));
            }
            let found: Vec<_> = self
                .pairs
                .iter()
                .enumerate()
                .filter(|(_, pair)| pair.selected(partition.map(|partition| partition.as_str())))
                .filter_map(|(i, p)| p.index.find(base).map(|b| (i, b)))
                .collect();
            let [(pair, bundle)] = found.as_slice() else {
                if found.is_empty() && plan.target_is_optional(i) {
                    continue;
                }
                return Err(Error::Missing(path.to_string()));
            };
            if let std::collections::btree_map::Entry::Vacant(entry) =
                bundles.entry((*pair, *bundle))
            {
                let p = &self.pairs[*pair];
                let pkg = io::file(&self.root, &p.pkg)?;
                let data = Bundle::read(&mut File::open(pkg)?, &p.index.entries()[*bundle])?;
                section_count += data.sections.len();
                if section_count > 200_000 {
                    return Err(Error::Invalid("bundle metadata limit"));
                }
                entry.insert(data);
            }
            if let RouteTarget::Section(name) = &target
                && !bundles[&(*pair, *bundle)]
                    .sections
                    .iter()
                    .any(|section| section.name == *name)
            {
                if plan.target_is_optional(i) {
                    continue;
                }
                return Err(Error::Missing(path.to_string()));
            }
            // PatchPlan order is low -> high precedence. Independent archive
            // entries compose; a later mutation of the same entry wins.
            let key = (*pair, *bundle, target.clone());
            if let Some(existing) = routes.get_mut(&key)
                && let (RouteAction::Transform(lower_recipe), RouteAction::Transform(higher_recipe)) =
                    (&mut existing.action, &action)
            {
                merge_archive_recipes(lower_recipe, higher_recipe);
                validate_archive_recipe(&*lower_recipe, path.as_str(), self.game)?;
                continue;
            }
            if let Some(existing) = routes.get_mut(&key)
                && let (
                    RouteAction::ListPatch {
                        kind: lower_kind,
                        patches: lower_patches,
                    },
                    RouteAction::ListPatch {
                        kind: higher_kind,
                        patches: higher_patches,
                    },
                ) = (&mut existing.action, &action)
                && lower_kind == higher_kind
            {
                lower_patches.extend(higher_patches.iter().cloned());
                continue;
            }
            routes.insert(
                key,
                Route {
                    pair: *pair,
                    bundle: *bundle,
                    target,
                    action,
                },
            );
        }
        Ok(routes.into_values().collect())
    }

    /// Identity of the observed executable, independent of patched asset containers.
    pub fn executable_digest(&self) -> Digest {
        self.executable_digest
    }

    /// Checks the entire plan before a previous profile is restored. No writes.
    pub fn validate_plan(&self, plan: &PatchPlan, observer: &mut Observer<'_>) -> Result<()> {
        self.routes(plan, observer).map(|_| ())
    }

    /// Routes direct files and independently constructible root BARs to
    /// manager-owned Panacea overlays. Existing direct targets stay in the
    /// native plan unless `prefer_direct_overlays` is enabled by a profile that
    /// already requires the runtime. Conditional missing targets are skipped;
    /// partitioned operations and recipes that need an unavailable base remain
    /// in the native plan so strict validation rejects them before any write.
    pub fn partition_panacea_overlays(
        &self,
        plan: &PatchPlan,
        prefer_direct_overlays: bool,
        prefer_structured_overlays: bool,
        observer: &mut Observer<'_>,
    ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
        if plan.installation() != self.id {
            return Err(Error::Invalid("plan belongs to a different installation"));
        }
        let mut assets = Vec::new();
        let mut optional_assets = Vec::new();
        let mut overlays = BTreeMap::<String, (usize, lua_backend::Overlay)>::new();
        let mut bundles = BTreeMap::new();
        let mut partitioned_direct = BTreeMap::<String, Option<ContentRef>>::new();
        for operation in plan.operations() {
            let AssetTarget::PartitionedPath { path, .. } = &operation.target else {
                continue;
            };
            let (PatchAction::Replace(content) | PatchAction::Add(content)) = &operation.action
            else {
                continue;
            };
            let key = path.as_str().to_ascii_lowercase();
            partitioned_direct
                .entry(key)
                .and_modify(|selected| {
                    if selected.as_ref() != Some(content) {
                        *selected = None;
                    }
                })
                .or_insert_with(|| Some(content.clone()));
        }
        for (index, operation) in plan.operations().iter().enumerate() {
            check(
                observer,
                "resolving-panacea-overlays",
                index as u64,
                plan.operations().len() as u64,
            )?;
            let direct = matches!(
                &operation.action,
                PatchAction::Replace(_) | PatchAction::Add(_)
            );
            let path = match &operation.target {
                AssetTarget::Path(path) => path,
                AssetTarget::PartitionedPath { partition, path }
                    if prefer_direct_overlays
                        && direct
                        && !plan.target_is_optional(index)
                        && partitioned_direct
                            .get(&path.as_str().to_ascii_lowercase())
                            .is_some_and(Option::is_some)
                        && self
                            .pairs
                            .iter()
                            .any(|pair| pair.matches_partition(partition.as_str())) =>
                {
                    path
                }
                _ => {
                    if plan.target_is_optional(index) {
                        optional_assets.push(assets.len());
                    }
                    assets.push(operation.clone());
                    continue;
                }
            };
            let target_exists = self.direct_target_exists(path.as_str(), &mut bundles)?;
            let structured = matches!(
                &operation.action,
                PatchAction::CopyOriginal(_)
                    | PatchAction::ListPatch { .. }
                    | PatchAction::Transform(_)
            );
            if target_exists
                && !((prefer_direct_overlays && direct)
                    || (prefer_structured_overlays && structured))
            {
                if plan.target_is_optional(index) {
                    optional_assets.push(assets.len());
                }
                assets.push(operation.clone());
                continue;
            }
            if !target_exists && plan.target_is_optional(index) {
                continue;
            }
            let key = path.as_str().to_ascii_lowercase();
            match &operation.action {
                PatchAction::Replace(content) | PatchAction::Add(content) => {
                    let overlay = lua_backend::overlay(self.game, path.as_str(), content.clone())?;
                    overlays.insert(key, (index, overlay));
                }
                PatchAction::CopyOriginal(source)
                    if target_exists && prefer_structured_overlays =>
                {
                    self.resolve_original_target(source)?;
                    let overlay =
                        lua_backend::original_overlay(self.game, path.as_str(), source.clone())?;
                    overlays.insert(key, (index, overlay));
                }
                PatchAction::ListPatch { kind, patches }
                    if target_exists && prefer_structured_overlays =>
                {
                    let route_target = path
                        .as_str()
                        .strip_prefix("remastered/")
                        .and_then(|value| value.rsplit_once('/'))
                        .map_or(RouteTarget::Base, |(_, section)| {
                            RouteTarget::Section(section.to_owned())
                        });
                    validate_root_list_patch(
                        self.game,
                        path.as_str(),
                        &route_target,
                        kind,
                        patches,
                    )?;
                    let patches = if let Some((_, lower)) = overlays.get(&key)
                        && let lua_backend::OverlayContent::OriginalListPatch {
                            kind: lower_kind,
                            patches: lower_patches,
                            ..
                        } = &lower.content
                        && lower_kind == kind
                    {
                        let mut merged = lower_patches.clone();
                        merged.extend(patches.iter().cloned());
                        merged
                    } else {
                        patches.clone()
                    };
                    let overlay = lua_backend::original_list_patch_overlay(
                        self.game,
                        path.as_str(),
                        operation.target.clone(),
                        *kind,
                        patches,
                    )?;
                    overlays.insert(key, (index, overlay));
                }
                PatchAction::Transform(recipe)
                    if !path
                        .as_str()
                        .to_ascii_lowercase()
                        .starts_with("remastered/") =>
                {
                    validate_archive_recipe(recipe, path.as_str(), self.game)?;
                    let overlay = if let Some((_, lower)) = overlays.get(&key) {
                        match &lower.content {
                            lua_backend::OverlayContent::Direct(base) => {
                                Some(lua_backend::archive_overlay(
                                    self.game,
                                    path.as_str(),
                                    Some(base.clone()),
                                    recipe.clone(),
                                )?)
                            }
                            lua_backend::OverlayContent::Archive {
                                base,
                                recipe: lower_recipe,
                            } => {
                                let mut merged = lower_recipe.clone();
                                merge_archive_recipes(&mut merged, recipe);
                                validate_archive_recipe(&merged, path.as_str(), self.game)?;
                                if base.is_some() || archive_recipe_can_create(&merged) {
                                    Some(lua_backend::archive_overlay(
                                        self.game,
                                        path.as_str(),
                                        base.clone(),
                                        merged,
                                    )?)
                                } else {
                                    None
                                }
                            }
                            lua_backend::OverlayContent::OriginalArchive {
                                source,
                                recipe: lower_recipe,
                            } => {
                                let mut merged = lower_recipe.clone();
                                merge_archive_recipes(&mut merged, recipe);
                                validate_archive_recipe(&merged, path.as_str(), self.game)?;
                                Some(lua_backend::original_archive_overlay(
                                    self.game,
                                    path.as_str(),
                                    source.clone(),
                                    merged,
                                )?)
                            }
                            lua_backend::OverlayContent::Original(_)
                            | lua_backend::OverlayContent::OriginalListPatch { .. } => {
                                Some(lua_backend::original_archive_overlay(
                                    self.game,
                                    path.as_str(),
                                    operation.target.clone(),
                                    recipe.clone(),
                                )?)
                            }
                        }
                    } else if target_exists && prefer_structured_overlays {
                        Some(lua_backend::original_archive_overlay(
                            self.game,
                            path.as_str(),
                            operation.target.clone(),
                            recipe.clone(),
                        )?)
                    } else if archive_recipe_can_create(recipe) {
                        Some(lua_backend::archive_overlay(
                            self.game,
                            path.as_str(),
                            None,
                            recipe.clone(),
                        )?)
                    } else {
                        None
                    };
                    if let Some(overlay) = overlay {
                        overlays.insert(key, (index, overlay));
                    } else {
                        assets.push(operation.clone());
                    }
                }
                _ => assets.push(operation.clone()),
            }
        }
        let mut overlays = overlays.into_values().collect::<Vec<_>>();
        overlays.sort_by_key(|(order, _)| *order);
        Ok((
            PatchPlan::new_with_optional_targets(plan.installation(), assets, optional_assets)
                .map_err(|_| Error::Invalid("asset plan size"))?,
            overlays.into_iter().map(|(_, overlay)| overlay).collect(),
        ))
    }

    fn direct_target_exists(
        &self,
        raw: &str,
        bundles: &mut BTreeMap<(usize, usize), Bundle>,
    ) -> Result<bool> {
        if raw.starts_with("scripts/")
            || raw.starts_with("dll/")
            || raw.starts_with("dlls/")
            || raw.eq_ignore_ascii_case("DBGHELP.dll")
            || raw.eq_ignore_ascii_case("LuaBackend.toml")
        {
            return Err(Error::Unsupported(raw.to_owned()));
        }
        let (base, section) = raw
            .strip_prefix("remastered/")
            .and_then(|value| value.rsplit_once('/'))
            .map_or((raw, None), |(base, section)| (base, Some(section)));
        if base.is_empty() || !base.is_ascii() || section.is_some_and(|section| section.is_empty())
        {
            return Err(Error::Unsupported(raw.to_owned()));
        }
        let found = self
            .pairs
            .iter()
            .enumerate()
            .filter(|(_, pair)| pair.implicit)
            .filter_map(|(pair, value)| value.index.find(base).map(|position| (pair, position)))
            .collect::<Vec<_>>();
        // Direct replacements can be served by the runtime overlay without
        // choosing a backing package. Presence is enough here; native routes
        // still reject an unpartitioned target that resolves to several HEDs.
        if section.is_none() {
            return Ok(!found.is_empty());
        }
        let [] = found.as_slice() else {
            let [(pair, position)] = found.as_slice() else {
                return Err(Error::Missing(raw.to_owned()));
            };
            if let Some(section) = section {
                if let std::collections::btree_map::Entry::Vacant(entry) =
                    bundles.entry((*pair, *position))
                {
                    let pair = &self.pairs[*pair];
                    let package = io::file(&self.root, &pair.pkg)?;
                    entry.insert(Bundle::read(
                        &mut File::open(package)?,
                        &pair.index.entries()[*position],
                    )?);
                }
                let bundle = &bundles[&(*pair, *position)];
                return Ok(bundle.sections.iter().any(|entry| entry.name == section));
            }
            return Ok(true);
        };
        Ok(false)
    }

    /// Resolves every target before creating files. Does not install or execute.
    /// `parent` must exist outside the game; use a sibling on the same volume.
    pub fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedPcHdBuild> {
        let routes = self.routes(plan, observer)?;
        self.revalidate(observer)?;
        let parent = io::root(parent)?;
        if parent.starts_with(&self.root) || self.root.starts_with(&parent) {
            return Err(Error::Invalid("staging must be outside the installation"));
        }
        let mut required = 16 * 1024 * 1024u64;
        let mut grouped: BTreeMap<usize, Vec<&Route>> = BTreeMap::new();
        for route in &routes {
            let route_required = match &route.action {
                RouteAction::Replace(content) => content
                    .size
                    .checked_mul(2)
                    .and_then(|size| size.checked_add(16))
                    .ok_or(Error::Invalid("staging size"))?,
                RouteAction::CopyOriginal(source) => self
                    .original_decoded_size(source)?
                    .checked_mul(2)
                    .and_then(|size| size.checked_add(16))
                    .ok_or(Error::Invalid("original source staging size"))?,
                RouteAction::ListPatch { patches, .. } => {
                    let patch_bytes = patches.iter().try_fold(0_u64, |total, patch| {
                        total
                            .checked_add(patch.size)
                            .ok_or(Error::Invalid("list patch staging size"))
                    })?;
                    let base_bytes = route_decoded_size(
                        &bundles_for_route(&self.root, &self.pairs[route.pair], route.bundle)?,
                        &route.target,
                    )?;
                    patch_bytes
                        .checked_mul(2)
                        .and_then(|size| size.checked_add(base_bytes))
                        .and_then(|size| size.checked_add(16))
                        .ok_or(Error::Invalid("list patch staging size"))?
                }
                RouteAction::Transform(recipe) => {
                    let recipe_bytes = recipe
                        .required_staging_bytes()
                        .map_err(|_| Error::Invalid("recipe staging size"))?;
                    let base_bytes = route_decoded_size(
                        &bundles_for_route(&self.root, &self.pairs[route.pair], route.bundle)?,
                        &route.target,
                    )?;
                    recipe_bytes
                        .checked_mul(2)
                        .and_then(|size| size.checked_add(base_bytes))
                        .and_then(|size| size.checked_add(16))
                        .ok_or(Error::Invalid("recipe staging size"))?
                }
            };
            required = required
                .checked_add(route_required)
                .ok_or(Error::Invalid("staging size"))?;
            grouped.entry(route.pair).or_default().push(route);
        }
        for &pair in grouped.keys() {
            let metadata = (self.pairs[pair].index.entries().len() as u64)
                .checked_mul(32)
                .and_then(|size| size.checked_add(self.pairs[pair].index.package_size()))
                .ok_or(Error::Invalid("staging size"))?;
            required = required
                .checked_add(metadata)
                .ok_or(Error::Invalid("staging size"))?;
        }
        let available = fs2::available_space(&parent)?;
        if required > available {
            return Err(Error::Space {
                required,
                available,
            });
        }
        let temporary = tempfile::Builder::new()
            .prefix(&format!("moogle-{game}-stage-", game = self.game))
            .tempdir_in(parent)?;
        let mut archive_sequence = 0_u64;
        let mut changes = Vec::new();
        let mut validations = Vec::new();
        for (position, items) in grouped {
            let pair = &self.pairs[position];
            let original_pkg = io::file(&self.root, &pair.pkg)?;
            let original_digest = io::hash(&original_pkg, observer)?;
            let mut replacements: BTreeMap<usize, Vec<Replacement>> = BTreeMap::new();
            let mut base_replacements: BTreeMap<usize, BaseReplacement> = BTreeMap::new();
            for (i, route) in items.iter().enumerate() {
                let payload = match &route.action {
                    RouteAction::Replace(content_ref) => stage_content(
                        content,
                        content_ref,
                        temporary.path().join(format!("payload-{position}-{i}")),
                        observer,
                    )?,
                    RouteAction::CopyOriginal(source) => {
                        let bytes = self.read_original_asset(source, observer)?;
                        let output_path = temporary
                            .path()
                            .join(format!("original-source-{position}-{i}"));
                        let mut output = File::create_new(&output_path)?;
                        output.write_all(&bytes)?;
                        output.sync_all()?;
                        drop(output);
                        let digest = io::hash(&output_path, observer)?;
                        BaseReplacement {
                            path: output_path,
                            size: bytes.len() as u64,
                            sha256: *digest.as_bytes(),
                        }
                    }
                    RouteAction::ListPatch { kind, patches } => {
                        let bundle =
                            &bundles_for_route(&self.root, &self.pairs[position], route.bundle)?;
                        let decoded_size =
                            usize::try_from(route_decoded_size(bundle, &route.target)?)
                                .map_err(|_| Error::Invalid("list table size"))?;
                        let maximum = match kind {
                            ListPatchKind::Kh1ArdResource => moogle_formats_kh1_ard::MAX_ARD_BYTES,
                            _ => moogle_formats_kh2_list::MAX_TABLE_BYTES,
                        };
                        if decoded_size > maximum {
                            return Err(Error::Invalid("list table size"));
                        }
                        let original_pkg = io::file(&self.root, &self.pairs[position].pkg)?;
                        let mut bytes = Vec::with_capacity(decoded_size);
                        copy_decoded_route(
                            bundle,
                            &route.target,
                            &mut File::open(original_pkg)?,
                            &mut bytes,
                            "reading-list-table",
                            observer,
                        )?;
                        let bytes =
                            apply_root_list_patches(kind, patches, bytes, content, observer)?;
                        let output_path =
                            temporary.path().join(format!("list-output-{position}-{i}"));
                        let mut output = File::create_new(&output_path)?;
                        output.write_all(&bytes)?;
                        output.sync_all()?;
                        drop(output);
                        let digest = io::hash(&output_path, observer)?;
                        BaseReplacement {
                            path: output_path,
                            size: bytes.len() as u64,
                            sha256: *digest.as_bytes(),
                        }
                    }
                    RouteAction::Transform(recipe) => {
                        let bundle =
                            &bundles_for_route(&self.root, &self.pairs[position], route.bundle)?;
                        let original_pkg = io::file(&self.root, &self.pairs[position].pkg)?;
                        let input_path = temporary
                            .path()
                            .join(format!("archive-input-{position}-{i}"));
                        let mut input_file = File::create_new(&input_path)?;
                        copy_decoded_route(
                            bundle,
                            &route.target,
                            &mut File::open(original_pkg)?,
                            &mut input_file,
                            "reading-archive",
                            observer,
                        )?;
                        input_file.sync_all()?;
                        drop(input_file);
                        if !is_bar_format(recipe.format) {
                            let output_path = rebuild_archive_recipe_file(
                                Some(self),
                                &input_path,
                                recipe,
                                content,
                                temporary.path(),
                                &mut archive_sequence,
                                observer,
                            )?;
                            let size = std::fs::metadata(&output_path)?.len();
                            let digest = io::hash(&output_path, observer)?;
                            BaseReplacement {
                                path: output_path,
                                size,
                                sha256: *digest.as_bytes(),
                            }
                        } else {
                            let mut edits = Vec::with_capacity(recipe.entries.len());
                            for (entry_index, entry) in recipe.entries.iter().enumerate() {
                                let selector = bar_selector(&entry.selector);
                                let bytes = match &entry.action {
                                    ArchiveEntryAction::Replace(content_ref) => {
                                        let mut bytes = Vec::with_capacity(
                                            usize::try_from(content_ref.size).map_err(|_| {
                                                Error::Invalid("recipe payload size")
                                            })?,
                                        );
                                        copy_verified_content(
                                            content,
                                            content_ref,
                                            &mut bytes,
                                            observer,
                                        )?;
                                        bytes
                                    }
                                    ArchiveEntryAction::CopyOriginal(source) => {
                                        self.read_original_asset(source, observer)?
                                    }
                                    ArchiveEntryAction::ListPatch { kind, patches } => {
                                        let mut input = File::open(&input_path)?;
                                        let input_length = input.metadata()?.len();
                                        let mut bytes = {
                                            let observer_cell =
                                                std::cell::RefCell::new(&mut *observer);
                                            read_entry_bounded(
                                                &mut input,
                                                input_length,
                                                selector,
                                                moogle_formats_kh2_list::MAX_TABLE_BYTES,
                                                &|| {
                                                    !(observer_cell.borrow_mut())(BuildEvent {
                                                        phase: "reading-list-table",
                                                        completed: 0,
                                                        total: 1,
                                                    })
                                                },
                                            )?
                                        };
                                        for (patch_index, patch) in patches.iter().enumerate() {
                                            let mut yaml = Vec::with_capacity(
                                                usize::try_from(patch.size).map_err(|_| {
                                                    Error::Invalid("list patch payload size")
                                                })?,
                                            );
                                            copy_verified_content(
                                                content, patch, &mut yaml, observer,
                                            )?;
                                            let observer_cell =
                                                std::cell::RefCell::new(&mut *observer);
                                            bytes = match kind {
                                            ListPatchKind::Kh1ArdResource => {
                                                return Err(Error::Unsupported(
                                                    "remastered KH1 ARD resource patch".into(),
                                                ));
                                            }
                                            ListPatchKind::Kh2Treasure => {
                                                moogle_formats_kh2_list::patch_treasure_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Command => {
                                                moogle_formats_kh2_list::patch_command_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Skeleton => {
                                                moogle_formats_kh2_list::patch_skeleton_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2ObjectEntry => {
                                                return Err(Error::Unsupported(
                                                    "nested object-entry list patch".into(),
                                                ));
                                            }
                                            ListPatchKind::Kh2LocalSet => {
                                                moogle_formats_kh2_list::patch_local_set_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Item => {
                                                moogle_formats_kh2_list::patch_item_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Shop => {
                                                moogle_formats_kh2_list::patch_shop_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Libretto => {
                                                moogle_formats_kh2_list::patch_libretto_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Selection => {
                                                return Err(Error::Unsupported(
                                                    "nested selection list patch".into(),
                                                ));
                                            }
                                            ListPatchKind::Kh2Jigsaw => {
                                                return Err(Error::Unsupported(
                                                    "nested jigsaw list patch".into(),
                                                ));
                                            }
                                            ListPatchKind::Kh2FormLevel => {
                                                moogle_formats_kh2_list::patch_form_level_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2LevelParams => {
                                                moogle_formats_kh2_list::patch_level_params_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2LevelUp => {
                                                moogle_formats_kh2_list::patch_level_up_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Bonus => {
                                                moogle_formats_kh2_list::patch_bonus_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Prize => {
                                                moogle_formats_kh2_list::patch_prize_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2BattleLevel => {
                                                moogle_formats_kh2_list::patch_battle_level_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Magic => {
                                                moogle_formats_kh2_list::patch_magic_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Limit => {
                                                moogle_formats_kh2_list::patch_limit_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Voice => {
                                                moogle_formats_kh2_list::patch_voice_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2EnemyParams => {
                                                moogle_formats_kh2_list::patch_enemy_params_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2SystemParams => {
                                                moogle_formats_kh2_list::patch_system_params_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Fmab => {
                                                moogle_formats_kh2_list::patch_fmab_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2PartyParams => {
                                                moogle_formats_kh2_list::patch_party_params_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2PlayerParams => {
                                                moogle_formats_kh2_list::patch_player_params_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2AttackParams => {
                                                moogle_formats_kh2_list::patch_attack_params_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2SoundInfo => {
                                                moogle_formats_kh2_list::patch_sound_info_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Went => {
                                                moogle_formats_kh2_list::patch_went_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Member => {
                                                moogle_formats_kh2_list::patch_member_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2AreaInfo => {
                                                moogle_formats_kh2_list::patch_area_info_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2Place => {
                                                moogle_formats_kh2_list::patch_place_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2SynthesisRecipe => {
                                                moogle_formats_kh2_list::patch_synthesis_recipe_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2SynthesisCondition => {
                                                moogle_formats_kh2_list::patch_synthesis_condition_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                            ListPatchKind::Kh2SynthesisLevel => {
                                                moogle_formats_kh2_list::patch_synthesis_level_table(
                                                    &bytes,
                                                    &yaml,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-list-table",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )?
                                            }
                                        };
                                        }
                                        bytes
                                    }
                                    ArchiveEntryAction::MessagePatch { kind, patches } => {
                                        let mut input = File::open(&input_path)?;
                                        let input_length = input.metadata()?.len();
                                        let mut bytes = {
                                            let observer_cell =
                                                std::cell::RefCell::new(&mut *observer);
                                            read_entry_bounded(
                                                &mut input,
                                                input_length,
                                                selector,
                                                moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
                                                &|| {
                                                    !(observer_cell.borrow_mut())(BuildEvent {
                                                        phase: "reading-message-list",
                                                        completed: 0,
                                                        total: 1,
                                                    })
                                                },
                                            )?
                                        };
                                        let language = match kind {
                                        MessagePatchKind::Kh2System { language } => match language {
                                            MessageLanguage::English => moogle_formats_kh2_message::MessageLanguage::English,
                                            MessageLanguage::French => moogle_formats_kh2_message::MessageLanguage::French,
                                            MessageLanguage::German => moogle_formats_kh2_message::MessageLanguage::German,
                                            MessageLanguage::Italian => moogle_formats_kh2_message::MessageLanguage::Italian,
                                            MessageLanguage::Spanish => moogle_formats_kh2_message::MessageLanguage::Spanish,
                                            MessageLanguage::Japanese => moogle_formats_kh2_message::MessageLanguage::Japanese,
                                        },
                                    };
                                        for (patch_index, patch) in patches.iter().enumerate() {
                                            let mut yaml = Vec::with_capacity(
                                                usize::try_from(patch.size).map_err(|_| {
                                                    Error::Invalid("message patch payload size")
                                                })?,
                                            );
                                            copy_verified_content(
                                                content, patch, &mut yaml, observer,
                                            )?;
                                            let observer_cell =
                                                std::cell::RefCell::new(&mut *observer);
                                            bytes =
                                                moogle_formats_kh2_message::patch_system_messages(
                                                    &bytes,
                                                    &yaml,
                                                    language,
                                                    &|| {
                                                        !(observer_cell.borrow_mut())(BuildEvent {
                                                            phase: "patching-message-list",
                                                            completed: patch_index as u64,
                                                            total: patches.len() as u64,
                                                        })
                                                    },
                                                )
                                                .map_err(|source| Error::MessagePatchAt {
                                                    path: patch.path.as_str().to_owned(),
                                                    source,
                                                })?;
                                        }
                                        bytes
                                    }
                                    ArchiveEntryAction::SpawnPoint { source } => {
                                        let mut yaml = Vec::with_capacity(
                                            usize::try_from(source.size).map_err(|_| {
                                                Error::Invalid("spawnpoint source size")
                                            })?,
                                        );
                                        copy_verified_content(
                                            content, source, &mut yaml, observer,
                                        )?;
                                        let observer_cell = std::cell::RefCell::new(&mut *observer);
                                        moogle_formats_kh2_spawnpoint::compile_spawnpoint(
                                            &yaml,
                                            &|| {
                                                !(observer_cell.borrow_mut())(BuildEvent {
                                                    phase: "compiling-spawnpoint",
                                                    completed: 0,
                                                    total: 1,
                                                })
                                            },
                                        )
                                        .map_err(
                                            |error| Error::SpawnPointAt {
                                                path: source.path.as_str().to_owned(),
                                                source: error,
                                            },
                                        )?
                                    }
                                    ArchiveEntryAction::AreaDataScript { sources } => {
                                        let mut input = File::open(&input_path)?;
                                        let input_length = input.metadata()?.len();
                                        let original = {
                                            let observer_cell =
                                                std::cell::RefCell::new(&mut *observer);
                                            read_entry_bounded(
                                            &mut input,
                                            input_length,
                                            selector,
                                            moogle_formats_kh2_areascript::MAX_AREA_SCRIPT_BYTES,
                                            &|| {
                                                !(observer_cell.borrow_mut())(BuildEvent {
                                                    phase: "reading-area-script",
                                                    completed: 0,
                                                    total: 1,
                                                })
                                            },
                                        )?
                                        };
                                        let mut owned_sources = Vec::with_capacity(sources.len());
                                        for source in sources {
                                            let mut bytes = Vec::with_capacity(
                                                usize::try_from(source.size).map_err(|_| {
                                                    Error::Invalid("area-script source size")
                                                })?,
                                            );
                                            copy_verified_content(
                                                content, source, &mut bytes, observer,
                                            )?;
                                            owned_sources.push(bytes);
                                        }
                                        let source_refs = owned_sources
                                            .iter()
                                            .map(Vec::as_slice)
                                            .collect::<Vec<_>>();
                                        let observer_cell = std::cell::RefCell::new(&mut *observer);
                                        moogle_formats_kh2_areascript::patch_area_script(
                                            &original,
                                            &source_refs,
                                            &|| {
                                                !(observer_cell.borrow_mut())(BuildEvent {
                                                    phase: "patching-area-script",
                                                    completed: 0,
                                                    total: sources.len() as u64,
                                                })
                                            },
                                        )?
                                    }
                                    ArchiveEntryAction::Transform(nested_recipe) => {
                                        let context = ArchiveBuildContext {
                                            installation: Some(self),
                                            content,
                                            temporary: temporary.path(),
                                        };
                                        rebuild_nested_archive_entry(
                                            &context,
                                            &input_path,
                                            selector,
                                            nested_recipe,
                                            &mut archive_sequence,
                                            observer,
                                        )?
                                    }
                                };
                                edits.push(BarReplacement {
                                    selector,
                                    bytes,
                                    insert_if_missing: archive_action_can_create_missing(
                                        &entry.action,
                                    ),
                                });
                                check(
                                    observer,
                                    "preparing-archive-recipe",
                                    entry_index as u64 + 1,
                                    recipe.entries.len() as u64,
                                )?;
                            }
                            let output_path = temporary
                                .path()
                                .join(format!("archive-output-{position}-{i}"));
                            let mut input = File::open(&input_path)?;
                            let input_length = input.metadata()?.len();
                            {
                                let observer_cell = std::cell::RefCell::new(&mut *observer);
                                moogle_formats_bar::rebuild_to_new_file(
                                    &mut input,
                                    input_length,
                                    &output_path,
                                    &edits,
                                    &|| {
                                        !(observer_cell.borrow_mut())(BuildEvent {
                                            phase: "building-archive",
                                            completed: 0,
                                            total: 1,
                                        })
                                    },
                                )?;
                            }
                            let size = std::fs::metadata(&output_path)?.len();
                            let digest = io::hash(&output_path, observer)?;
                            BaseReplacement {
                                path: output_path,
                                size,
                                sha256: *digest.as_bytes(),
                            }
                        }
                    }
                };
                match &route.target {
                    RouteTarget::Base => {
                        base_replacements.insert(route.bundle, payload);
                    }
                    RouteTarget::Section(name) => replacements
                        .entry(route.bundle)
                        .or_default()
                        .push(Replacement {
                            name: name.clone(),
                            path: payload.path,
                            size: payload.size,
                            sha256: payload.sha256,
                        }),
                }
            }
            let hed_path = relative(format!("{position}.hed"));
            let pkg_path = relative(format!("{position}.pkg"));
            let mut hed = File::create_new(temporary.path().join(hed_path.as_path()))?;
            let mut pkg = File::create_new(temporary.path().join(pkg_path.as_path()))?;
            let index = rebuild_with_base(
                &pair.index,
                &mut File::open(&original_pkg)?,
                &replacements,
                &base_replacements,
                &mut hed,
                &mut pkg,
                &mut |done, total| {
                    observer(BuildEvent {
                        phase: "building-package",
                        completed: done,
                        total,
                    })
                },
            )?;
            hed.sync_all()?;
            pkg.sync_all()?;
            drop(hed);
            drop(pkg);
            if io::hash(&original_pkg, observer)? != original_digest {
                return Err(Error::Changed);
            }
            for (destination, staged_path, digest) in [
                (&pair.pkg, pkg_path, original_digest),
                (&pair.hed, hed_path, pair.hed_digest),
            ] {
                let new_digest = io::hash(&temporary.path().join(staged_path.as_path()), observer)?;
                changes.push(StagedChange {
                    destination: relative(destination),
                    staged_path,
                    new_digest,
                    original_digest: Some(digest),
                });
            }
            validations.push(PairValidation {
                hed: relative(&pair.hed),
                pkg: relative(&pair.pkg),
                index,
                affected: replacements
                    .keys()
                    .chain(base_replacements.keys())
                    .copied()
                    .collect(),
            });
        }
        self.revalidate(observer)?;
        let prepared = PreparedPcHdBuild {
            game: self.game,
            build: StagedBuild {
                plan_id: plan.id(),
                staging_root: temporary.path().to_owned(),
                changes,
            },
            _temporary: temporary,
            root: self.root.clone(),
            plan: plan.clone(),
            pairs: validations,
            executable: self.executable.clone(),
            executable_digest: self.executable_digest,
            lua_review: None,
        };
        // Every staged file was hashed immediately above to create its
        // StagedChange digest. Validate the container structure now without a
        // second full-file pass; FileInstaller later copies the output into its
        // owned snapshot and calls `validate` with digest verification again
        // before any game file can change.
        prepared.validate_structure(&prepared.build, observer)?;
        Ok(prepared)
    }

    fn revalidate(&self, observer: &mut Observer<'_>) -> Result<()> {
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

macro_rules! delegate_original_assets {
    ($($adapter:ty),+ $(,)?) => {
        $(
            impl OriginalAssetProvider for $adapter {
                fn original_asset_size(&self, source: &AssetTarget) -> Result<u64> {
                    self.0.original_decoded_size(source)
                }

                fn read_original_asset(
                    &self,
                    source: &AssetTarget,
                    observer: &mut Observer<'_>,
                ) -> Result<Vec<u8>> {
                    self.0.read_original_asset(source, observer)
                }
            }
        )+
    };
}

delegate_original_assets!(RecomPcAdapter, Kh2PcAdapter, BbsPcAdapter, DddPcAdapter);

impl RecomPcAdapter {
    /// Checks Re:CoM's individual executable and explicit-language HED.
    /// The supplied identity must be persisted by the calling application.
    pub fn open(
        root: &Path,
        language: &str,
        id: InstallationId,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Ok(Self(Kh1PcAdapter::open_spec(
            root,
            language,
            id,
            PC_15_PRODUCT,
            RECOM_GAME,
            &RECOM_PACKAGES,
            observer,
        )?))
    }

    pub fn installation_id(&self) -> InstallationId {
        self.0.installation_id()
    }

    pub fn fingerprint(&self) -> &str {
        self.0.fingerprint()
    }

    pub fn packages(&self) -> Vec<PairSummary> {
        self.0.packages()
    }

    pub fn inspect_asset(&self, base_path: &str) -> Result<Bundle> {
        self.0.inspect_asset(base_path)
    }

    pub fn inspect_decoded_asset(
        &self,
        base_path: &str,
        observer: &mut Observer<'_>,
    ) -> Result<DecodedAssetSummary> {
        self.0.inspect_decoded_asset(base_path, observer)
    }

    pub fn executable_digest(&self) -> Digest {
        self.0.executable_digest()
    }

    pub fn validate_plan(&self, plan: &PatchPlan, observer: &mut Observer<'_>) -> Result<()> {
        self.0.validate_plan(plan, observer)
    }

    pub fn partition_panacea_overlays(
        &self,
        plan: &PatchPlan,
        prefer_direct_overlays: bool,
        prefer_structured_overlays: bool,
        observer: &mut Observer<'_>,
    ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
        self.0.partition_panacea_overlays(
            plan,
            prefer_direct_overlays,
            prefer_structured_overlays,
            observer,
        )
    }

    pub fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedPcHdBuild> {
        self.0.prepare(plan, content, parent, observer)
    }
}

impl Kh2PcAdapter {
    /// Checks KH2's individual executable and the six explicit-language HEDs.
    /// The supplied identity must be persisted by the calling application.
    pub fn open(
        root: &Path,
        language: &str,
        id: InstallationId,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Ok(Self(Kh1PcAdapter::open_spec(
            root,
            language,
            id,
            PC_15_PRODUCT,
            KH2_GAME,
            &KH2_PACKAGES,
            observer,
        )?))
    }

    pub fn installation_id(&self) -> InstallationId {
        self.0.installation_id()
    }

    pub fn fingerprint(&self) -> &str {
        self.0.fingerprint()
    }

    pub fn packages(&self) -> Vec<PairSummary> {
        self.0.packages()
    }

    pub fn inspect_asset(&self, base_path: &str) -> Result<Bundle> {
        self.0.inspect_asset(base_path)
    }

    pub fn inspect_decoded_asset(
        &self,
        base_path: &str,
        observer: &mut Observer<'_>,
    ) -> Result<DecodedAssetSummary> {
        self.0.inspect_decoded_asset(base_path, observer)
    }

    pub fn executable_digest(&self) -> Digest {
        self.0.executable_digest()
    }

    pub fn validate_plan(&self, plan: &PatchPlan, observer: &mut Observer<'_>) -> Result<()> {
        self.0.validate_plan(plan, observer)
    }

    pub fn partition_panacea_overlays(
        &self,
        plan: &PatchPlan,
        prefer_direct_overlays: bool,
        prefer_structured_overlays: bool,
        observer: &mut Observer<'_>,
    ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
        self.0.partition_panacea_overlays(
            plan,
            prefer_direct_overlays,
            prefer_structured_overlays,
            observer,
        )
    }

    pub fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedPcHdBuild> {
        self.0.prepare(plan, content, parent, observer)
    }
}

impl BbsPcAdapter {
    /// Checks BBS's individual executable and the four explicit-language HEDs.
    /// The supplied identity must be persisted by the calling application.
    pub fn open(
        root: &Path,
        language: &str,
        id: InstallationId,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Ok(Self(Kh1PcAdapter::open_spec(
            root,
            language,
            id,
            PC_15_PRODUCT,
            BBS_GAME,
            &BBS_PACKAGES,
            observer,
        )?))
    }

    pub fn installation_id(&self) -> InstallationId {
        self.0.installation_id()
    }

    pub fn fingerprint(&self) -> &str {
        self.0.fingerprint()
    }

    pub fn packages(&self) -> Vec<PairSummary> {
        self.0.packages()
    }

    pub fn inspect_asset(&self, base_path: &str) -> Result<Bundle> {
        self.0.inspect_asset(base_path)
    }

    pub fn inspect_decoded_asset(
        &self,
        base_path: &str,
        observer: &mut Observer<'_>,
    ) -> Result<DecodedAssetSummary> {
        self.0.inspect_decoded_asset(base_path, observer)
    }

    pub fn executable_digest(&self) -> Digest {
        self.0.executable_digest()
    }

    pub fn validate_plan(&self, plan: &PatchPlan, observer: &mut Observer<'_>) -> Result<()> {
        self.0.validate_plan(plan, observer)
    }

    pub fn partition_panacea_overlays(
        &self,
        plan: &PatchPlan,
        prefer_direct_overlays: bool,
        prefer_structured_overlays: bool,
        observer: &mut Observer<'_>,
    ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
        self.0.partition_panacea_overlays(
            plan,
            prefer_direct_overlays,
            prefer_structured_overlays,
            observer,
        )
    }

    pub fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedPcHdBuild> {
        self.0.prepare(plan, content, parent, observer)
    }
}

impl DddPcAdapter {
    /// Checks Dream Drop Distance's individual executable and four explicit-language HEDs.
    /// The supplied identity must be persisted by the calling application.
    pub fn open(
        root: &Path,
        language: &str,
        id: InstallationId,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Ok(Self(Kh1PcAdapter::open_spec(
            root,
            language,
            id,
            PC_28_PRODUCT,
            DDD_GAME,
            &DDD_PACKAGES,
            observer,
        )?))
    }

    pub fn installation_id(&self) -> InstallationId {
        self.0.installation_id()
    }

    pub fn fingerprint(&self) -> &str {
        self.0.fingerprint()
    }

    pub fn packages(&self) -> Vec<PairSummary> {
        self.0.packages()
    }

    pub fn inspect_asset(&self, base_path: &str) -> Result<Bundle> {
        self.0.inspect_asset(base_path)
    }

    pub fn inspect_decoded_asset(
        &self,
        base_path: &str,
        observer: &mut Observer<'_>,
    ) -> Result<DecodedAssetSummary> {
        self.0.inspect_decoded_asset(base_path, observer)
    }

    pub fn executable_digest(&self) -> Digest {
        self.0.executable_digest()
    }

    pub fn validate_plan(&self, plan: &PatchPlan, observer: &mut Observer<'_>) -> Result<()> {
        self.0.validate_plan(plan, observer)
    }

    pub fn partition_panacea_overlays(
        &self,
        plan: &PatchPlan,
        prefer_direct_overlays: bool,
        prefer_structured_overlays: bool,
        observer: &mut Observer<'_>,
    ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
        self.0.partition_panacea_overlays(
            plan,
            prefer_direct_overlays,
            prefer_structured_overlays,
            observer,
        )
    }

    pub fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedPcHdBuild> {
        self.0.prepare(plan, content, parent, observer)
    }
}

impl PreparedPcHdBuild {
    pub fn build(&self) -> &StagedBuild {
        &self.build
    }
    /// Applies only this adapter's prepared plan; snapshots are structurally
    /// revalidated inside FileInstaller before commit. Caller MUST keep the game
    /// and store updater stopped, and retain the stable installation ID/journal.
    pub fn install(
        &self,
        build_observer: &mut Observer<'_>,
        install_observer: &mut dyn FnMut(InstallEvent) -> InstallControl,
    ) -> Result<TransactionId> {
        if let Some(reviewed) = &self.lua_review
            && !reviewed.revalidate(&self.root, build_observer)?
        {
            return Err(Error::Changed);
        }
        if io::hash(&self.executable, build_observer)? != self.executable_digest {
            return Err(Error::Changed);
        }
        let mut installer = FileInstaller::open(&self.root, self.plan.installation())?;
        installer.set_shared_files(lua_backend::shared_file);
        let id = installer.install(
            &self.plan,
            &self.build,
            |snapshot| {
                self.validate(snapshot, build_observer)
                    .map_err(|e| InstallError::Io(std::io::Error::other(e.to_string())))
            },
            install_observer,
        )?;
        Ok(id)
    }

    /// Accepts the installer-owned snapshot paths, never trusts their contents.
    fn validate(&self, snapshot: &StagedBuild, observer: &mut Observer<'_>) -> Result<()> {
        self.validate_snapshot(snapshot, observer, true)
    }

    fn validate_structure(
        &self,
        snapshot: &StagedBuild,
        observer: &mut Observer<'_>,
    ) -> Result<()> {
        self.validate_snapshot(snapshot, observer, false)
    }

    fn validate_snapshot(
        &self,
        snapshot: &StagedBuild,
        observer: &mut Observer<'_>,
        verify_digests: bool,
    ) -> Result<()> {
        if snapshot.plan_id != self.plan.id() || snapshot.changes.len() != self.build.changes.len()
        {
            return Err(Error::Changed);
        }
        let root = io::root(&snapshot.staging_root)?;
        let mut files = BTreeMap::new();
        for expected in &self.build.changes {
            let matching: Vec<_> = snapshot
                .changes
                .iter()
                .filter(|c| c.destination == expected.destination)
                .collect();
            let [actual] = matching.as_slice() else {
                return Err(Error::Changed);
            };
            if actual.new_digest != expected.new_digest
                || actual.original_digest != expected.original_digest
            {
                return Err(Error::Changed);
            }
            let file = io::file(&root, actual.staged_path.as_path())?;
            if verify_digests && io::hash(&file, observer)? != expected.new_digest {
                return Err(Error::Changed);
            }
            files.insert(expected.destination.clone(), file);
        }
        for pair in &self.pairs {
            let pkg_path = &files[&pair.pkg];
            let mut pkg = File::open(pkg_path)?;
            let index = Index::read(&mut File::open(&files[&pair.hed])?, pkg.metadata()?.len())?;
            if index != pair.index {
                return Err(Error::Changed);
            }
            for &position in &pair.affected {
                Bundle::read(&mut pkg, &index.entries()[position])?;
            }
        }
        Ok(())
    }
}

fn relative(path: impl Into<PathBuf>) -> InstallPath {
    InstallPath::new(path).expect("adapter-owned path")
}
fn check(
    observer: &mut Observer<'_>,
    phase: &'static str,
    completed: u64,
    total: u64,
) -> Result<()> {
    if !observer(BuildEvent {
        phase,
        completed,
        total,
    }) {
        return Err(Error::Cancelled);
    }
    Ok(())
}
struct PayloadWriter<'a, 'b> {
    file: &'a mut dyn Write,
    expected: u64,
    written: u64,
    hash: Sha256,
    observer: &'a mut Observer<'b>,
}

struct ArchiveBuildContext<'a> {
    installation: Option<&'a dyn OriginalAssetProvider>,
    content: &'a dyn ContentProvider,
    temporary: &'a Path,
}

fn rebuild_nested_archive_entry(
    context: &ArchiveBuildContext<'_>,
    parent: &Path,
    selector: BarSelector,
    recipe: &ArchiveRecipe,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let bytes = read_archive_entry(
        parent,
        selector,
        MAX_NESTED_ARCHIVE_BYTES,
        "reading-nested-archive",
        observer,
    );
    let input_path = next_archive_path(context.temporary, sequence, "input")?;
    match bytes {
        Ok(bytes) => {
            let mut input = File::create_new(&input_path)?;
            input.write_all(&bytes)?;
            input.sync_all()?;
        }
        Err(Error::Archive(BarError::Selector)) if archive_recipe_can_create(recipe) => {
            let motionset =
                bar_motionset(recipe.format).ok_or(Error::Invalid("new BAR recipe format"))?;
            let observer_cell = std::cell::RefCell::new(&mut *observer);
            create_bar_to_new_file(&input_path, motionset, &[], &|| {
                !(observer_cell.borrow_mut())(BuildEvent {
                    phase: "creating-nested-archive",
                    completed: 0,
                    total: 1,
                })
            })?;
        }
        Err(error) => return Err(error),
    }

    let output_path = rebuild_archive_recipe_file(
        context.installation,
        &input_path,
        recipe,
        context.content,
        context.temporary,
        sequence,
        observer,
    )?;
    let result = read_file_bounded(
        &output_path,
        MAX_NESTED_ARCHIVE_BYTES,
        "reading-rebuilt-archive",
        observer,
    );
    std::fs::remove_file(&output_path)?;
    std::fs::remove_file(&input_path)?;
    result
}

fn rebuild_archive_recipe_file(
    installation: Option<&dyn OriginalAssetProvider>,
    input_path: &Path,
    recipe: &ArchiveRecipe,
    content: &dyn ContentProvider,
    temporary: &Path,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<PathBuf> {
    if recipe.format == ArchiveFormat::Imgz {
        return rebuild_imgz_recipe_file(
            input_path, recipe, content, temporary, sequence, observer,
        );
    }
    if recipe.format == ArchiveFormat::BbsArc {
        return rebuild_bbs_arc_recipe_file(
            installation,
            input_path,
            recipe,
            content,
            temporary,
            sequence,
            observer,
        );
    }
    let context = ArchiveBuildContext {
        installation,
        content,
        temporary,
    };
    let mut edits = Vec::with_capacity(recipe.entries.len());
    for (entry_index, entry) in recipe.entries.iter().enumerate() {
        let selector = bar_selector(&entry.selector);
        let bytes = materialize_archive_entry(
            &context,
            input_path,
            selector,
            &entry.action,
            sequence,
            observer,
        )?;
        edits.push(BarReplacement {
            selector,
            bytes,
            insert_if_missing: archive_action_can_create_missing(&entry.action),
        });
        check(
            observer,
            "preparing-nested-archive-recipe",
            entry_index as u64 + 1,
            recipe.entries.len() as u64,
        )?;
    }
    let output_path = next_archive_path(temporary, sequence, "output")?;
    let mut input = File::open(input_path)?;
    let input_length = input.metadata()?.len();
    {
        let observer_cell = std::cell::RefCell::new(&mut *observer);
        moogle_formats_bar::rebuild_to_new_file(
            &mut input,
            input_length,
            &output_path,
            &edits,
            &|| {
                !(observer_cell.borrow_mut())(BuildEvent {
                    phase: "building-nested-archive",
                    completed: 0,
                    total: 1,
                })
            },
        )?;
    }
    Ok(output_path)
}

fn rebuild_bbs_arc_recipe_file(
    installation: Option<&dyn OriginalAssetProvider>,
    input_path: &Path,
    recipe: &ArchiveRecipe,
    content: &dyn ContentProvider,
    temporary: &Path,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<PathBuf> {
    let mut replacements = Vec::with_capacity(recipe.entries.len());
    for (entry_index, entry) in recipe.entries.iter().enumerate() {
        let ArchiveEntrySelector::Name(name) = &entry.selector else {
            return Err(Error::Invalid("BBS ARC selector"));
        };
        let bytes = match &entry.action {
            ArchiveEntryAction::Replace(source) => {
                let mut bytes = Vec::with_capacity(
                    usize::try_from(source.size)
                        .map_err(|_| Error::Invalid("BBS ARC payload size"))?,
                );
                copy_verified_content(content, source, &mut bytes, observer)?;
                bytes
            }
            ArchiveEntryAction::CopyOriginal(source) => installation
                .ok_or_else(|| Error::Unsupported("original source overlay".into()))?
                .read_original_asset(source, observer)?,
            ArchiveEntryAction::Transform(nested) if nested.format == ArchiveFormat::BbsArc => {
                let mut input = File::open(input_path)?;
                let input_length = input.metadata()?.len();
                let observer_cell = std::cell::RefCell::new(&mut *observer);
                let bytes = moogle_formats_bbs_arc::read_entry_bounded(
                    &mut input,
                    input_length,
                    name,
                    MAX_NESTED_ARCHIVE_BYTES,
                    &|| {
                        !(observer_cell.borrow_mut())(BuildEvent {
                            phase: "reading-nested-bbs-arc",
                            completed: 0,
                            total: 1,
                        })
                    },
                )?;
                let nested_input = next_archive_path(temporary, sequence, "bbs-arc-input")?;
                let mut nested_file = File::create_new(&nested_input)?;
                nested_file.write_all(&bytes)?;
                nested_file.sync_all()?;
                drop(nested_file);
                let nested_output = rebuild_archive_recipe_file(
                    installation,
                    &nested_input,
                    nested,
                    content,
                    temporary,
                    sequence,
                    observer,
                )?;
                let result = read_file_bounded(
                    &nested_output,
                    MAX_NESTED_ARCHIVE_BYTES,
                    "reading-rebuilt-bbs-arc",
                    observer,
                );
                std::fs::remove_file(&nested_output)?;
                std::fs::remove_file(&nested_input)?;
                result?
            }
            _ => return Err(Error::Invalid("BBS ARC action")),
        };
        replacements.push(moogle_formats_bbs_arc::Replacement {
            name: name.clone(),
            bytes,
        });
        check(
            observer,
            "preparing-bbs-arc-recipe",
            entry_index as u64 + 1,
            recipe.entries.len() as u64,
        )?;
    }
    let output_path = next_archive_path(temporary, sequence, "bbs-arc-output")?;
    let mut input = File::open(input_path)?;
    let input_length = input.metadata()?.len();
    {
        let observer_cell = std::cell::RefCell::new(&mut *observer);
        moogle_formats_bbs_arc::rebuild_to_new_file(
            &mut input,
            input_length,
            &output_path,
            &replacements,
            &|| {
                !(observer_cell.borrow_mut())(BuildEvent {
                    phase: "building-bbs-arc",
                    completed: 0,
                    total: 1,
                })
            },
        )?;
    }
    Ok(output_path)
}

fn rebuild_imgz_recipe_file(
    input_path: &Path,
    recipe: &ArchiveRecipe,
    content: &dyn ContentProvider,
    temporary: &Path,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<PathBuf> {
    let input = read_file_bounded(
        input_path,
        moogle_formats_kh2_image::MAX_IMGZ_BYTES,
        "reading-imgz",
        observer,
    )?;
    let mut replacements = Vec::with_capacity(recipe.entries.len());
    for (entry_index, entry) in recipe.entries.iter().enumerate() {
        let ArchiveEntrySelector::Position(index) = entry.selector else {
            return Err(Error::Invalid("IMGZ selector"));
        };
        let ArchiveEntryAction::Replace(source) = &entry.action else {
            return Err(Error::Invalid("IMGZ action"));
        };
        let mut image = Vec::with_capacity(
            usize::try_from(source.size).map_err(|_| Error::Invalid("IMGZ payload size"))?,
        );
        copy_verified_content(content, source, &mut image, observer)?;
        replacements.push((index, image));
        check(
            observer,
            "preparing-imgz-recipe",
            entry_index as u64 + 1,
            recipe.entries.len() as u64,
        )?;
    }
    let observer_cell = std::cell::RefCell::new(&mut *observer);
    let output = match moogle_formats_kh2_image::patch_imgz(&input, &replacements, &|| {
        !(observer_cell.borrow_mut())(BuildEvent {
            phase: "building-imgz",
            completed: 0,
            total: 1,
        })
    }) {
        Err(moogle_formats_kh2_image::ImageError::Cancelled) => return Err(Error::Cancelled),
        result => result?,
    };
    let output_path = next_archive_path(temporary, sequence, "imgz-output")?;
    let mut file = File::create_new(&output_path)?;
    file.write_all(&output)?;
    file.sync_all()?;
    Ok(output_path)
}

fn materialize_archive_entry(
    context: &ArchiveBuildContext<'_>,
    input_path: &Path,
    selector: BarSelector,
    action: &ArchiveEntryAction,
    sequence: &mut u64,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    match action {
        ArchiveEntryAction::Replace(content_ref) => {
            let mut bytes = Vec::with_capacity(
                usize::try_from(content_ref.size)
                    .map_err(|_| Error::Invalid("recipe payload size"))?,
            );
            copy_verified_content(context.content, content_ref, &mut bytes, observer)?;
            Ok(bytes)
        }
        ArchiveEntryAction::CopyOriginal(source) => context
            .installation
            .ok_or_else(|| Error::Unsupported("original source overlay".into()))?
            .read_original_asset(source, observer),
        ArchiveEntryAction::ListPatch { kind, patches } => patch_archive_list_entry(
            input_path,
            selector,
            kind,
            patches,
            context.content,
            observer,
        ),
        ArchiveEntryAction::MessagePatch { kind, patches } => patch_archive_message_entry(
            input_path,
            selector,
            kind,
            patches,
            context.content,
            observer,
        ),
        ArchiveEntryAction::SpawnPoint { source } => {
            let mut yaml = Vec::with_capacity(
                usize::try_from(source.size)
                    .map_err(|_| Error::Invalid("spawnpoint source size"))?,
            );
            copy_verified_content(context.content, source, &mut yaml, observer)?;
            let observer_cell = std::cell::RefCell::new(&mut *observer);
            Ok(
                moogle_formats_kh2_spawnpoint::compile_spawnpoint(&yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "compiling-spawnpoint",
                        completed: 0,
                        total: 1,
                    })
                })
                .map_err(|error| Error::SpawnPointAt {
                    path: source.path.as_str().to_owned(),
                    source: error,
                })?,
            )
        }
        ArchiveEntryAction::AreaDataScript { sources } => {
            patch_archive_area_script(input_path, selector, sources, context.content, observer)
        }
        ArchiveEntryAction::Transform(recipe) => {
            rebuild_nested_archive_entry(context, input_path, selector, recipe, sequence, observer)
        }
    }
}

fn patch_kh2_list_table(
    kind: &ListPatchKind,
    original: &[u8],
    yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>> {
    Ok(match kind {
        ListPatchKind::Kh1ArdResource => {
            return Err(Error::Unsupported(
                "KH1 ARD resource is not a KH2 list table".into(),
            ));
        }
        ListPatchKind::Kh2Treasure => {
            moogle_formats_kh2_list::patch_treasure_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Command => {
            moogle_formats_kh2_list::patch_command_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Skeleton => {
            moogle_formats_kh2_list::patch_skeleton_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2ObjectEntry => {
            moogle_formats_kh2_list::patch_object_entry_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2LocalSet => {
            moogle_formats_kh2_list::patch_local_set_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Item => {
            moogle_formats_kh2_list::patch_item_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Shop => {
            moogle_formats_kh2_list::patch_shop_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Libretto => {
            moogle_formats_kh2_list::patch_libretto_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Selection => {
            moogle_formats_kh2_list::patch_selection_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Jigsaw => {
            moogle_formats_kh2_list::patch_jigsaw_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2FormLevel => {
            moogle_formats_kh2_list::patch_form_level_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2LevelParams => {
            moogle_formats_kh2_list::patch_level_params_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2LevelUp => {
            moogle_formats_kh2_list::patch_level_up_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Bonus => {
            moogle_formats_kh2_list::patch_bonus_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Prize => {
            moogle_formats_kh2_list::patch_prize_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2BattleLevel => {
            moogle_formats_kh2_list::patch_battle_level_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Magic => {
            moogle_formats_kh2_list::patch_magic_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Limit => {
            moogle_formats_kh2_list::patch_limit_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Voice => {
            moogle_formats_kh2_list::patch_voice_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2EnemyParams => {
            moogle_formats_kh2_list::patch_enemy_params_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2SystemParams => {
            moogle_formats_kh2_list::patch_system_params_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Fmab => {
            moogle_formats_kh2_list::patch_fmab_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2PartyParams => {
            moogle_formats_kh2_list::patch_party_params_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2PlayerParams => {
            moogle_formats_kh2_list::patch_player_params_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2AttackParams => {
            moogle_formats_kh2_list::patch_attack_params_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2SoundInfo => {
            moogle_formats_kh2_list::patch_sound_info_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Went => {
            moogle_formats_kh2_list::patch_went_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Member => {
            moogle_formats_kh2_list::patch_member_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2AreaInfo => {
            moogle_formats_kh2_list::patch_area_info_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2Place => {
            moogle_formats_kh2_list::patch_place_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2SynthesisRecipe => {
            moogle_formats_kh2_list::patch_synthesis_recipe_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2SynthesisCondition => {
            moogle_formats_kh2_list::patch_synthesis_condition_table(original, yaml, cancel)?
        }
        ListPatchKind::Kh2SynthesisLevel => {
            moogle_formats_kh2_list::patch_synthesis_level_table(original, yaml, cancel)?
        }
    })
}

pub(crate) fn apply_root_list_patches(
    kind: &ListPatchKind,
    patches: &[ContentRef],
    mut bytes: Vec<u8>,
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let maximum = match kind {
        ListPatchKind::Kh1ArdResource => moogle_formats_kh1_ard::MAX_ARD_BYTES,
        _ => moogle_formats_kh2_list::MAX_TABLE_BYTES,
    };
    if bytes.len() > maximum {
        return Err(Error::Invalid("list table size"));
    }
    for (patch_index, patch) in patches.iter().enumerate() {
        let mut yaml = Vec::with_capacity(
            usize::try_from(patch.size).map_err(|_| Error::Invalid("list patch payload size"))?,
        );
        copy_verified_content(content, patch, &mut yaml, observer)?;
        let observer_cell = std::cell::RefCell::new(&mut *observer);
        let cancelled = || {
            !(observer_cell.borrow_mut())(BuildEvent {
                phase: "patching-list-table",
                completed: patch_index as u64,
                total: patches.len() as u64,
            })
        };
        bytes = if *kind == ListPatchKind::Kh1ArdResource {
            moogle_formats_kh1_ard::patch_resource_names(&bytes, &yaml, &cancelled)?
        } else {
            patch_kh2_list_table(kind, &bytes, &yaml, &cancelled)?
        };
    }
    Ok(bytes)
}

fn validate_root_list_patch(
    game: &str,
    path: &str,
    target: &RouteTarget,
    kind: &ListPatchKind,
    patches: &[ContentRef],
) -> Result<()> {
    let supported = match (game, path, kind) {
        (GAME, path, ListPatchKind::Kh1ArdResource) => path.to_ascii_lowercase().ends_with(".ard"),
        (KH2_GAME, path, ListPatchKind::Kh2ObjectEntry) => {
            path.eq_ignore_ascii_case("00objentry.bin")
        }
        (KH2_GAME, path, ListPatchKind::Kh2Selection) => path.eq_ignore_ascii_case("14mission.bin"),
        (KH2_GAME, path, ListPatchKind::Kh2Jigsaw) => path.eq_ignore_ascii_case("15jigsaw.bin"),
        (
            KH2_GAME,
            path,
            ListPatchKind::Kh2SynthesisRecipe
            | ListPatchKind::Kh2SynthesisCondition
            | ListPatchKind::Kh2SynthesisLevel,
        ) => path.eq_ignore_ascii_case("synthesis.bin"),
        _ => false,
    };
    if *target != RouteTarget::Base || !supported || patches.is_empty() {
        return Err(Error::Unsupported(format!("root list patch: {path}")));
    }
    Ok(())
}

fn patch_archive_list_entry(
    input_path: &Path,
    selector: BarSelector,
    kind: &ListPatchKind,
    patches: &[ContentRef],
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut bytes = read_archive_entry(
        input_path,
        selector,
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        "reading-list-table",
        observer,
    )?;
    for (patch_index, patch) in patches.iter().enumerate() {
        let mut yaml = Vec::with_capacity(
            usize::try_from(patch.size).map_err(|_| Error::Invalid("list patch payload size"))?,
        );
        copy_verified_content(content, patch, &mut yaml, observer)?;
        let observer_cell = std::cell::RefCell::new(&mut *observer);
        bytes = match kind {
            ListPatchKind::Kh1ArdResource => {
                return Err(Error::Unsupported("nested KH1 ARD resource patch".into()));
            }
            ListPatchKind::Kh2Treasure => {
                moogle_formats_kh2_list::patch_treasure_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Command => {
                moogle_formats_kh2_list::patch_command_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Skeleton => {
                moogle_formats_kh2_list::patch_skeleton_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2ObjectEntry => {
                return Err(Error::Unsupported("nested object-entry list patch".into()));
            }
            ListPatchKind::Kh2LocalSet => {
                moogle_formats_kh2_list::patch_local_set_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Item => {
                moogle_formats_kh2_list::patch_item_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Shop => {
                moogle_formats_kh2_list::patch_shop_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Libretto => {
                moogle_formats_kh2_list::patch_libretto_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Selection => {
                return Err(Error::Unsupported("nested selection list patch".into()));
            }
            ListPatchKind::Kh2Jigsaw => {
                return Err(Error::Unsupported("nested jigsaw list patch".into()));
            }
            ListPatchKind::Kh2FormLevel => {
                moogle_formats_kh2_list::patch_form_level_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2LevelParams => {
                moogle_formats_kh2_list::patch_level_params_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2LevelUp => {
                moogle_formats_kh2_list::patch_level_up_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Bonus => {
                moogle_formats_kh2_list::patch_bonus_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Prize => {
                moogle_formats_kh2_list::patch_prize_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2BattleLevel => {
                moogle_formats_kh2_list::patch_battle_level_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Magic => {
                moogle_formats_kh2_list::patch_magic_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Limit => {
                moogle_formats_kh2_list::patch_limit_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Voice => {
                moogle_formats_kh2_list::patch_voice_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2EnemyParams => {
                moogle_formats_kh2_list::patch_enemy_params_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2SystemParams => {
                moogle_formats_kh2_list::patch_system_params_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Fmab => {
                moogle_formats_kh2_list::patch_fmab_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2PartyParams => {
                moogle_formats_kh2_list::patch_party_params_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2PlayerParams => {
                moogle_formats_kh2_list::patch_player_params_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2AttackParams => {
                moogle_formats_kh2_list::patch_attack_params_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2SoundInfo => {
                moogle_formats_kh2_list::patch_sound_info_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Went => {
                moogle_formats_kh2_list::patch_went_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Member => {
                moogle_formats_kh2_list::patch_member_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2AreaInfo => {
                moogle_formats_kh2_list::patch_area_info_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2Place => {
                moogle_formats_kh2_list::patch_place_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2SynthesisRecipe => {
                moogle_formats_kh2_list::patch_synthesis_recipe_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2SynthesisCondition => {
                moogle_formats_kh2_list::patch_synthesis_condition_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
            ListPatchKind::Kh2SynthesisLevel => {
                moogle_formats_kh2_list::patch_synthesis_level_table(&bytes, &yaml, &|| {
                    !(observer_cell.borrow_mut())(BuildEvent {
                        phase: "patching-list-table",
                        completed: patch_index as u64,
                        total: patches.len() as u64,
                    })
                })?
            }
        };
    }
    Ok(bytes)
}

fn patch_archive_message_entry(
    input_path: &Path,
    selector: BarSelector,
    kind: &MessagePatchKind,
    patches: &[ContentRef],
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut bytes = read_archive_entry(
        input_path,
        selector,
        moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
        "reading-message-list",
        observer,
    )?;
    let language = match kind {
        MessagePatchKind::Kh2System { language } => match language {
            MessageLanguage::English => moogle_formats_kh2_message::MessageLanguage::English,
            MessageLanguage::French => moogle_formats_kh2_message::MessageLanguage::French,
            MessageLanguage::German => moogle_formats_kh2_message::MessageLanguage::German,
            MessageLanguage::Italian => moogle_formats_kh2_message::MessageLanguage::Italian,
            MessageLanguage::Spanish => moogle_formats_kh2_message::MessageLanguage::Spanish,
            MessageLanguage::Japanese => moogle_formats_kh2_message::MessageLanguage::Japanese,
        },
    };
    for (patch_index, patch) in patches.iter().enumerate() {
        let mut yaml = Vec::with_capacity(
            usize::try_from(patch.size)
                .map_err(|_| Error::Invalid("message patch payload size"))?,
        );
        copy_verified_content(content, patch, &mut yaml, observer)?;
        let observer_cell = std::cell::RefCell::new(&mut *observer);
        bytes = moogle_formats_kh2_message::patch_system_messages(&bytes, &yaml, language, &|| {
            !(observer_cell.borrow_mut())(BuildEvent {
                phase: "patching-message-list",
                completed: patch_index as u64,
                total: patches.len() as u64,
            })
        })
        .map_err(|source| Error::MessagePatchAt {
            path: patch.path.as_str().to_owned(),
            source,
        })?;
    }
    Ok(bytes)
}

fn patch_archive_area_script(
    input_path: &Path,
    selector: BarSelector,
    sources: &[ContentRef],
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let original = read_archive_entry(
        input_path,
        selector,
        moogle_formats_kh2_areascript::MAX_AREA_SCRIPT_BYTES,
        "reading-area-script",
        observer,
    )?;
    let mut owned_sources = Vec::with_capacity(sources.len());
    for source in sources {
        let mut bytes = Vec::with_capacity(
            usize::try_from(source.size).map_err(|_| Error::Invalid("area-script source size"))?,
        );
        copy_verified_content(content, source, &mut bytes, observer)?;
        owned_sources.push(bytes);
    }
    let source_refs = owned_sources.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let observer_cell = std::cell::RefCell::new(&mut *observer);
    Ok(moogle_formats_kh2_areascript::patch_area_script(
        &original,
        &source_refs,
        &|| {
            !(observer_cell.borrow_mut())(BuildEvent {
                phase: "patching-area-script",
                completed: 0,
                total: sources.len() as u64,
            })
        },
    )?)
}

fn next_archive_path(temporary: &Path, sequence: &mut u64, suffix: &str) -> Result<PathBuf> {
    let current = *sequence;
    *sequence = sequence
        .checked_add(1)
        .ok_or(Error::Invalid("nested archive sequence"))?;
    Ok(temporary.join(format!("nested-archive-{current}-{suffix}")))
}

fn read_archive_entry(
    path: &Path,
    selector: BarSelector,
    maximum: usize,
    phase: &'static str,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut input = File::open(path)?;
    let input_length = input.metadata()?.len();
    let observer_cell = std::cell::RefCell::new(&mut *observer);
    read_entry_bounded(&mut input, input_length, selector, maximum, &|| {
        !(observer_cell.borrow_mut())(BuildEvent {
            phase,
            completed: 0,
            total: 1,
        })
    })
    .map_err(Into::into)
}

fn read_file_bounded(
    path: &Path,
    maximum: usize,
    phase: &'static str,
    observer: &mut Observer<'_>,
) -> Result<Vec<u8>> {
    let mut input = File::open(path)?;
    let length = usize::try_from(input.metadata()?.len())
        .map_err(|_| Error::Invalid("nested archive size"))?;
    if length > maximum {
        return Err(Error::Unsupported(
            "nested archive exceeds the safe limit".into(),
        ));
    }
    let mut output = Vec::with_capacity(length);
    let mut buffer = [0_u8; 64 * 1024];
    while output.len() < length {
        check(observer, phase, output.len() as u64, length as u64)?;
        let size = (length - output.len()).min(buffer.len());
        input.read_exact(&mut buffer[..size])?;
        output.extend_from_slice(&buffer[..size]);
    }
    check(observer, phase, length as u64, length as u64)?;
    Ok(output)
}

fn libretto_selector_matches(target: &str, selector: &ArchiveEntrySelector) -> bool {
    let target = target.to_ascii_lowercase();
    let Some(world) = target
        .strip_prefix("libretto-")
        .and_then(|value| value.strip_suffix(".bar"))
    else {
        return false;
    };
    let world = world.as_bytes();
    if world.len() != 2 || !world.iter().all(u8::is_ascii_lowercase) {
        return false;
    }
    matches!(
        selector,
        ArchiveEntrySelector::Named {
            kind: 2,
            name
        } if *name == [world[0], world[1], 0, 0]
    )
}

fn sound_info_selector_matches(selector: &ArchiveEntrySelector) -> bool {
    let ArchiveEntrySelector::Named {
        kind: 2,
        name: [first, second, 0, 0],
    } = selector
    else {
        return false;
    };
    const WORLD_CODES: [[u8; 2]; 19] = [
        *b"zz", *b"es", *b"tt", *b"di", *b"hb", *b"bb", *b"he", *b"al", *b"mu", *b"po", *b"lk",
        *b"lm", *b"dc", *b"wi", *b"nm", *b"wm", *b"ca", *b"tr", *b"eh",
    ];
    WORLD_CODES.contains(&[*first, *second])
}

fn place_selector_matches(target: &str, selector: &ArchiveEntrySelector) -> bool {
    let target = target.to_ascii_lowercase();
    let Some(language) = target
        .strip_prefix("msg/")
        .and_then(|value| value.strip_suffix("/place.bin"))
    else {
        return false;
    };
    if !matches!(language, "jp" | "us" | "fr" | "gr" | "it" | "sp") {
        return false;
    }
    sound_info_selector_matches(selector)
}

fn validate_archive_recipe(recipe: &ArchiveRecipe, target: &str, game: &str) -> Result<()> {
    let payload = recipe
        .required_staging_bytes()
        .map_err(|_| Error::Invalid("recipe payload size"))?;
    if payload > MAX_ARCHIVE_RECIPE_PAYLOAD {
        return Err(Error::Unsupported(format!("archive recipe: {target}")));
    }
    let mut entry_count = 0_usize;
    validate_archive_recipe_at(recipe, target, game, 1, &mut entry_count, &mut Vec::new())
}

fn validate_archive_recipe_at(
    recipe: &ArchiveRecipe,
    target: &str,
    game: &str,
    depth: usize,
    entry_count: &mut usize,
    ancestors: &mut Vec<ArchiveEntrySelector>,
) -> Result<()> {
    if depth > MAX_ARCHIVE_RECIPE_DEPTH {
        return Err(Error::Unsupported(format!("archive recipe: {target}")));
    }
    if recipe.entries.is_empty() {
        return Err(Error::Unsupported(format!("archive recipe: {target}")));
    }
    if recipe.format == ArchiveFormat::Imgz {
        if game != KH2_GAME {
            return Err(Error::Unsupported(format!("IMGZ recipe: {target}")));
        }
        let mut total = 0_u64;
        for entry in &recipe.entries {
            *entry_count = entry_count
                .checked_add(1)
                .ok_or(Error::Invalid("archive recipe entry count"))?;
            if *entry_count > MAX_ARCHIVE_RECIPE_ENTRIES {
                return Err(Error::Unsupported(format!("IMGZ recipe: {target}")));
            }
            let ArchiveEntrySelector::Position(position) = entry.selector else {
                return Err(Error::Unsupported(format!("IMGZ recipe: {target}")));
            };
            if usize::try_from(position).map_or(true, |position| {
                position >= moogle_formats_kh2_image::MAX_IMGZ_IMAGES
            }) {
                return Err(Error::Unsupported(format!("IMGZ recipe: {target}")));
            }
            let ArchiveEntryAction::Replace(content) = &entry.action else {
                return Err(Error::Unsupported(format!("IMGZ recipe: {target}")));
            };
            if content.size > MAX_PAYLOAD {
                return Err(Error::Unsupported(format!("IMGZ recipe: {target}")));
            }
            total = total
                .checked_add(content.size)
                .ok_or(Error::Invalid("recipe payload size"))?;
            if total > MAX_ARCHIVE_RECIPE_PAYLOAD {
                return Err(Error::Unsupported(format!("IMGZ recipe: {target}")));
            }
        }
        return Ok(());
    }
    if recipe.format == ArchiveFormat::BbsArc {
        if game != BBS_GAME {
            return Err(Error::Unsupported(format!("BBS ARC recipe: {target}")));
        }
        let mut total = 0_u64;
        for entry in &recipe.entries {
            *entry_count = entry_count
                .checked_add(1)
                .ok_or(Error::Invalid("archive recipe entry count"))?;
            if *entry_count > MAX_ARCHIVE_RECIPE_ENTRIES {
                return Err(Error::Unsupported(format!("BBS ARC recipe: {target}")));
            }
            let ArchiveEntrySelector::Name(name) = &entry.selector else {
                return Err(Error::Unsupported(format!("BBS ARC recipe: {target}")));
            };
            if !moogle_formats_bbs_arc::valid_name(name) {
                return Err(Error::Unsupported(format!("BBS ARC recipe: {target}")));
            }
            match &entry.action {
                ArchiveEntryAction::Replace(content) => {
                    if content.size > MAX_PAYLOAD {
                        return Err(Error::Unsupported(format!("BBS ARC recipe: {target}")));
                    }
                    total = total
                        .checked_add(content.size)
                        .ok_or(Error::Invalid("recipe payload size"))?;
                }
                ArchiveEntryAction::CopyOriginal(_) => {}
                ArchiveEntryAction::Transform(nested) if nested.format == ArchiveFormat::BbsArc => {
                    ancestors.push(entry.selector.clone());
                    let result = validate_archive_recipe_at(
                        nested,
                        target,
                        game,
                        depth + 1,
                        entry_count,
                        ancestors,
                    );
                    ancestors.pop();
                    result?;
                }
                _ => {
                    return Err(Error::Unsupported(format!("BBS ARC recipe: {target}")));
                }
            }
            if total > MAX_ARCHIVE_RECIPE_PAYLOAD {
                return Err(Error::Unsupported(format!("BBS ARC recipe: {target}")));
            }
        }
        return Ok(());
    }
    if !is_bar_format(recipe.format) {
        return Err(Error::Unsupported(format!("archive recipe: {target}")));
    }
    if matches!(
        recipe.format,
        ArchiveFormat::BarV1Player | ArchiveFormat::BarV1Raw
    ) && game != KH2_GAME
    {
        return Err(Error::Unsupported(format!(
            "motion-set BAR recipe: {target}"
        )));
    }
    let mut total = 0_u64;
    for entry in &recipe.entries {
        *entry_count = entry_count
            .checked_add(1)
            .ok_or(Error::Invalid("archive recipe entry count"))?;
        if *entry_count > MAX_ARCHIVE_RECIPE_ENTRIES {
            return Err(Error::Unsupported(format!("archive recipe: {target}")));
        }
        match &entry.action {
            ArchiveEntryAction::Replace(content) => {
                total = total
                    .checked_add(content.size)
                    .ok_or(Error::Invalid("recipe payload size"))?;
                if content.size > MAX_PAYLOAD {
                    return Err(Error::Unsupported(format!("archive recipe: {target}")));
                }
            }
            ArchiveEntryAction::CopyOriginal(_) => {}
            ArchiveEntryAction::ListPatch { kind, patches } => {
                let supported_target = match kind {
                    ListPatchKind::Kh1ArdResource => false,
                    ListPatchKind::Kh2Treasure => matches!(
                        entry.selector,
                        ArchiveEntrySelector::Named {
                            kind: 2,
                            name: [b't', b'r', b's', b'r']
                        }
                    ),
                    ListPatchKind::Kh2Command => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'c', b'm', b'd', 0]
                                }
                            )
                    }
                    ListPatchKind::Kh2Skeleton => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b's', b'k', b'l', b't']
                                }
                            )
                    }
                    ListPatchKind::Kh2LocalSet => {
                        target.eq_ignore_ascii_case("07localset.bin")
                            && matches!(entry.selector, ArchiveEntrySelector::Position(4))
                    }
                    ListPatchKind::Kh2ObjectEntry => false,
                    ListPatchKind::Kh2Item => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'i', b't', b'e', b'm']
                                }
                            )
                    }
                    ListPatchKind::Kh2Shop => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b's', b'h', b'o', b'p']
                                }
                            )
                    }
                    ListPatchKind::Kh2Libretto => {
                        libretto_selector_matches(target, &entry.selector)
                    }
                    ListPatchKind::Kh2Selection => false,
                    ListPatchKind::Kh2Jigsaw => false,
                    ListPatchKind::Kh2FormLevel => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'f', b'm', b'l', b'v']
                                }
                            )
                    }
                    ListPatchKind::Kh2LevelParams => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'l', b'v', b'p', b'm']
                                }
                            )
                    }
                    ListPatchKind::Kh2LevelUp => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'l', b'v', b'u', b'p']
                                }
                            )
                    }
                    ListPatchKind::Kh2Bonus => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'b', b'o', b'n', b's']
                                }
                            )
                    }
                    ListPatchKind::Kh2Prize => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'p', b'r', b'z', b't']
                                }
                            )
                    }
                    ListPatchKind::Kh2BattleLevel => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'b', b't', b'l', b'v']
                                }
                            )
                    }
                    ListPatchKind::Kh2Magic => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'm', b'a', b'g', b'c']
                                }
                            )
                    }
                    ListPatchKind::Kh2Limit => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'l', b'i', b'm', b't']
                                }
                            )
                    }
                    ListPatchKind::Kh2Voice => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'v', b't', b'b', b'l']
                                }
                            )
                    }
                    ListPatchKind::Kh2EnemyParams => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'e', b'n', b'm', b'p']
                                }
                            )
                    }
                    ListPatchKind::Kh2SystemParams => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && ancestors.as_slice()
                                == [ArchiveEntrySelector::Named {
                                    kind: 1,
                                    name: *b"pref",
                                }]
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name
                                } if name == *b"sstm"
                            )
                    }
                    ListPatchKind::Kh2Fmab => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && ancestors.as_slice()
                                == [ArchiveEntrySelector::Named {
                                    kind: 1,
                                    name: *b"pref",
                                }]
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name
                                } if name == *b"fmab"
                            )
                    }
                    ListPatchKind::Kh2PartyParams => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && ancestors.as_slice()
                                == [ArchiveEntrySelector::Named {
                                    kind: 1,
                                    name: *b"pref",
                                }]
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name
                                } if name == *b"prty"
                            )
                    }
                    ListPatchKind::Kh2PlayerParams => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && ancestors.is_empty()
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name
                                } if name == *b"plrp"
                            )
                    }
                    ListPatchKind::Kh2AttackParams => {
                        target.eq_ignore_ascii_case("00battle.bin")
                            && ancestors.is_empty()
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'a', b't', b'k', b'p']
                                }
                            )
                    }
                    ListPatchKind::Kh2SoundInfo => {
                        target.eq_ignore_ascii_case("12soundinfo.bar")
                            && ancestors.is_empty()
                            && sound_info_selector_matches(&entry.selector)
                    }
                    ListPatchKind::Kh2Went => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && ancestors.is_empty()
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'w', b'e', b'n', b't']
                                }
                            )
                    }
                    ListPatchKind::Kh2Member => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && ancestors.is_empty()
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'm', b'e', b'm', b't']
                                }
                            )
                    }
                    ListPatchKind::Kh2AreaInfo => {
                        target.eq_ignore_ascii_case("03system.bin")
                            && ancestors.is_empty()
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 2,
                                    name: [b'a', b'r', b'i', b'f']
                                }
                            )
                    }
                    ListPatchKind::Kh2Place => {
                        ancestors.is_empty() && place_selector_matches(target, &entry.selector)
                    }
                    ListPatchKind::Kh2SynthesisRecipe => {
                        ancestors.is_empty()
                            && target.eq_ignore_ascii_case("mixdata.bar")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 45,
                                    name: [b'r', b'e', b'c', b'i']
                                }
                            )
                    }
                    ListPatchKind::Kh2SynthesisCondition => {
                        ancestors.is_empty()
                            && target.eq_ignore_ascii_case("mixdata.bar")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 45,
                                    name: [b'c', b'o', b'n', b'd']
                                }
                            )
                    }
                    ListPatchKind::Kh2SynthesisLevel => {
                        ancestors.is_empty()
                            && target.eq_ignore_ascii_case("mixdata.bar")
                            && matches!(
                                entry.selector,
                                ArchiveEntrySelector::Named {
                                    kind: 45,
                                    name: [b'l', b'e', b'v', b'e']
                                }
                            )
                    }
                };
                if game != KH2_GAME || patches.is_empty() || !supported_target {
                    return Err(Error::Unsupported(format!("list patch: {target}")));
                }
                for patch in patches {
                    if patch.size > moogle_formats_kh2_list::MAX_PATCH_BYTES as u64 {
                        return Err(Error::Unsupported(format!("list patch: {target}")));
                    }
                    total = total
                        .checked_add(patch.size)
                        .ok_or(Error::Invalid("recipe payload size"))?;
                }
            }
            ArchiveEntryAction::MessagePatch { kind, patches } => {
                let supported = matches!(
                    kind,
                    MessagePatchKind::Kh2System {
                        language: MessageLanguage::English
                            | MessageLanguage::French
                            | MessageLanguage::German
                            | MessageLanguage::Italian
                            | MessageLanguage::Spanish
                            | MessageLanguage::Japanese
                    }
                );
                if game != KH2_GAME || patches.is_empty() || !supported {
                    return Err(Error::Unsupported(format!("message patch: {target}")));
                }
                for patch in patches {
                    if patch.size > moogle_formats_kh2_message::MAX_PATCH_BYTES as u64 {
                        return Err(Error::Unsupported(format!("message patch: {target}")));
                    }
                    total = total
                        .checked_add(patch.size)
                        .ok_or(Error::Invalid("recipe payload size"))?;
                }
            }
            ArchiveEntryAction::SpawnPoint { source } => {
                if game != KH2_GAME
                    || source.size > moogle_formats_kh2_spawnpoint::MAX_SPAWNPOINT_YAML_BYTES as u64
                {
                    return Err(Error::Unsupported(format!("spawnpoint: {target}")));
                }
                total = total
                    .checked_add(source.size)
                    .ok_or(Error::Invalid("recipe payload size"))?;
            }
            ArchiveEntryAction::AreaDataScript { sources } => {
                if game != KH2_GAME || sources.is_empty() {
                    return Err(Error::Unsupported(format!("area-data script: {target}")));
                }
                for source in sources {
                    if source.size
                        > moogle_formats_kh2_areascript::MAX_AREA_SCRIPT_SOURCE_BYTES as u64
                    {
                        return Err(Error::Unsupported(format!("area-data script: {target}")));
                    }
                    total = total
                        .checked_add(source.size)
                        .ok_or(Error::Invalid("recipe payload size"))?;
                }
            }
            ArchiveEntryAction::Transform(nested) => {
                ancestors.push(entry.selector.clone());
                let result = validate_archive_recipe_at(
                    nested,
                    target,
                    game,
                    depth + 1,
                    entry_count,
                    ancestors,
                );
                ancestors.pop();
                result?;
            }
        }
        if total > MAX_ARCHIVE_RECIPE_PAYLOAD {
            return Err(Error::Unsupported(format!("archive recipe: {target}")));
        }
    }
    Ok(())
}

fn bar_selector(selector: &ArchiveEntrySelector) -> BarSelector {
    match selector {
        ArchiveEntrySelector::Position(position) => BarSelector::Position(*position as usize),
        ArchiveEntrySelector::Named { kind, name } => BarSelector::Named {
            kind: *kind,
            name: *name,
        },
        ArchiveEntrySelector::Name(_) => unreachable!("validated BAR selector"),
    }
}

fn bundles_for_route(root: &Path, pair: &Pair, bundle: usize) -> Result<Bundle> {
    let mut pkg = File::open(io::file(root, &pair.pkg)?)?;
    Bundle::read(&mut pkg, &pair.index.entries()[bundle]).map_err(Into::into)
}

fn route_decoded_size(bundle: &Bundle, target: &RouteTarget) -> Result<u64> {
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

fn copy_decoded_route(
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

fn copy_verified_content(
    provider: &dyn ContentProvider,
    content: &ContentRef,
    output: &mut dyn Write,
    observer: &mut Observer<'_>,
) -> Result<()> {
    let mut writer = PayloadWriter {
        file: output,
        expected: content.size,
        written: 0,
        hash: Sha256::new(),
        observer,
    };
    if let Err(error) = provider.copy_to(content, &mut writer) {
        check(
            writer.observer,
            "reading-mod",
            writer.written,
            writer.expected,
        )?;
        return Err(error.into());
    }
    if writer.written != writer.expected
        || Digest::new(writer.hash.finalize().into()) != content.digest
    {
        return Err(Error::Changed);
    }
    Ok(())
}

fn stage_content(
    provider: &dyn ContentProvider,
    content: &ContentRef,
    path: PathBuf,
    observer: &mut Observer<'_>,
) -> Result<BaseReplacement> {
    let mut file = File::create_new(&path)?;
    copy_verified_content(provider, content, &mut file, observer)?;
    file.sync_all()?;
    Ok(BaseReplacement {
        path,
        size: content.size,
        sha256: *content.digest.as_bytes(),
    })
}
impl Write for PayloadWriter<'_, '_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() as u64 > self.expected - self.written {
            return Err(std::io::Error::other("mod content exceeds declared size"));
        }
        if !(self.observer)(BuildEvent {
            phase: "reading-mod",
            completed: self.written,
            total: self.expected,
        }) {
            return Err(std::io::Error::other("mod content copy cancelled"));
        }
        self.file.write_all(bytes)?;
        self.hash.update(bytes);
        self.written += bytes.len() as u64;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

#[cfg(test)]
mod tests;
