use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_adapter_kh1_pc::{
    BBS_GAME, BbsPcAdapter, DDD_EDITION, DDD_GAME, DddPcAdapter, EDITION, GAME, KH2_GAME,
    Kh1PcAdapter, Kh2PcAdapter, OriginalAssetProvider, PreparedPcHdBuild, RECOM_GAME,
    RecomPcAdapter, lua_backend,
};
use moogle_domain::{ContentRef, Digest, InstallationId, PatchPlan};
use moogle_mod_package::ModPackage;
use std::io::Write;
use std::path::Path;

use super::Result;

pub(super) struct Packages(pub(super) Vec<ModPackage>);

impl ContentProvider for Packages {
    fn copy_to(
        &self,
        content: &ContentRef,
        output: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        self.0
            .iter()
            .find(|p| p.manifest().id == content.package)
            .ok_or_else(|| AdapterError::Other("Resolved package missing".into()))?
            .copy_content_to(content, output)
            .map_err(|e| AdapterError::Other(e.to_string()))
    }
}

pub(super) enum PcAdapter {
    Kh1(Kh1PcAdapter),
    Recom(RecomPcAdapter),
    Kh2(Kh2PcAdapter),
    Bbs(BbsPcAdapter),
    Ddd(DddPcAdapter),
}

impl PcAdapter {
    pub(super) fn open(
        game: &str,
        root: &Path,
        language: &str,
        id: InstallationId,
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<Self> {
        match game {
            GAME => Kh1PcAdapter::open(root, language, id, observer)
                .map(Self::Kh1)
                .map_err(|error| error.to_string()),
            RECOM_GAME => RecomPcAdapter::open(root, language, id, observer)
                .map(Self::Recom)
                .map_err(|error| error.to_string()),
            KH2_GAME => Kh2PcAdapter::open(root, language, id, observer)
                .map(Self::Kh2)
                .map_err(|error| error.to_string()),
            BBS_GAME => BbsPcAdapter::open(root, language, id, observer)
                .map(Self::Bbs)
                .map_err(|error| error.to_string()),
            DDD_GAME => DddPcAdapter::open(root, language, id, observer)
                .map(Self::Ddd)
                .map_err(|error| error.to_string()),
            _ => Err("Installing mods for this game is not supported yet.".into()),
        }
    }

    pub(super) fn fingerprint(&self) -> &str {
        match self {
            Self::Kh1(adapter) => adapter.fingerprint(),
            Self::Recom(adapter) => adapter.fingerprint(),
            Self::Kh2(adapter) => adapter.fingerprint(),
            Self::Bbs(adapter) => adapter.fingerprint(),
            Self::Ddd(adapter) => adapter.fingerprint(),
        }
    }

    pub(super) fn executable_digest(&self) -> Digest {
        match self {
            Self::Kh1(adapter) => adapter.executable_digest(),
            Self::Recom(adapter) => adapter.executable_digest(),
            Self::Kh2(adapter) => adapter.executable_digest(),
            Self::Bbs(adapter) => adapter.executable_digest(),
            Self::Ddd(adapter) => adapter.executable_digest(),
        }
    }

    pub(super) fn validate_plan(
        &self,
        plan: &PatchPlan,
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<()> {
        match self {
            Self::Kh1(adapter) => adapter.validate_plan(plan, observer),
            Self::Recom(adapter) => adapter.validate_plan(plan, observer),
            Self::Kh2(adapter) => adapter.validate_plan(plan, observer),
            Self::Bbs(adapter) => adapter.validate_plan(plan, observer),
            Self::Ddd(adapter) => adapter.validate_plan(plan, observer),
        }
        .map_err(|error| error.to_string())
    }

    pub(super) fn partition_panacea_overlays(
        &self,
        plan: &PatchPlan,
        prefer_direct_overlays: bool,
        prefer_structured_overlays: bool,
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
        match self {
            Self::Kh1(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
            Self::Recom(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
            Self::Kh2(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
            Self::Bbs(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
            Self::Ddd(adapter) => adapter.partition_panacea_overlays(
                plan,
                prefer_direct_overlays,
                prefer_structured_overlays,
                observer,
            ),
        }
        .map_err(|error| error.to_string())
    }

    pub(super) fn original_assets(&self) -> &dyn OriginalAssetProvider {
        match self {
            Self::Kh1(adapter) => adapter,
            Self::Recom(adapter) => adapter,
            Self::Kh2(adapter) => adapter,
            Self::Bbs(adapter) => adapter,
            Self::Ddd(adapter) => adapter,
        }
    }

    pub(super) fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<PreparedPcHdBuild> {
        match self {
            Self::Kh1(adapter) => adapter.prepare(plan, content, parent, observer),
            Self::Recom(adapter) => adapter.prepare(plan, content, parent, observer),
            Self::Kh2(adapter) => adapter.prepare(plan, content, parent, observer),
            Self::Bbs(adapter) => adapter.prepare(plan, content, parent, observer),
            Self::Ddd(adapter) => adapter.prepare(plan, content, parent, observer),
        }
        .map_err(|error| error.to_string())
    }
}

pub(super) fn edition_for_game(game: &str) -> Option<&'static str> {
    match game {
        GAME | RECOM_GAME | KH2_GAME | BBS_GAME => Some(EDITION),
        DDD_GAME => Some(DDD_EDITION),
        _ => None,
    }
}
