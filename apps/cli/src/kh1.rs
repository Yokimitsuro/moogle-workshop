use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_adapter_kh1_pc::{
    BBS_GAME, BbsPcAdapter, DDD_EDITION, DDD_GAME, DddPcAdapter, DecodedAssetSummary, EDITION,
    GAME, KH2_GAME, Kh1PcAdapter, Kh2PcAdapter, PairSummary, PreparedPcHdBuild, RECOM_GAME,
    RecomPcAdapter,
};
use moogle_domain::{ContentRef, InstallationId, PatchOperation, PatchPlan};
use moogle_mod_package::{ModPackage, PackageLimits};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

enum Adapter {
    Kh1(Kh1PcAdapter),
    Recom(RecomPcAdapter),
    Kh2(Kh2PcAdapter),
    Bbs(BbsPcAdapter),
    Ddd(DddPcAdapter),
}

impl Adapter {
    fn open(game: &str, root: &Path, language: &str) -> Result<Self> {
        match game {
            GAME => Ok(Self::Kh1(Kh1PcAdapter::open(
                root,
                language,
                InstallationId::new(),
                &mut |_| true,
            )?)),
            RECOM_GAME => Ok(Self::Recom(RecomPcAdapter::open(
                root,
                language,
                InstallationId::new(),
                &mut |_| true,
            )?)),
            KH2_GAME => Ok(Self::Kh2(Kh2PcAdapter::open(
                root,
                language,
                InstallationId::new(),
                &mut |_| true,
            )?)),
            BBS_GAME => Ok(Self::Bbs(BbsPcAdapter::open(
                root,
                language,
                InstallationId::new(),
                &mut |_| true,
            )?)),
            DDD_GAME => Ok(Self::Ddd(DddPcAdapter::open(
                root,
                language,
                InstallationId::new(),
                &mut |_| true,
            )?)),
            _ => Err("Unsupported PC HD game".into()),
        }
    }

    fn fingerprint(&self) -> &str {
        match self {
            Self::Kh1(adapter) => adapter.fingerprint(),
            Self::Recom(adapter) => adapter.fingerprint(),
            Self::Kh2(adapter) => adapter.fingerprint(),
            Self::Bbs(adapter) => adapter.fingerprint(),
            Self::Ddd(adapter) => adapter.fingerprint(),
        }
    }

    fn installation_id(&self) -> InstallationId {
        match self {
            Self::Kh1(adapter) => adapter.installation_id(),
            Self::Recom(adapter) => adapter.installation_id(),
            Self::Kh2(adapter) => adapter.installation_id(),
            Self::Bbs(adapter) => adapter.installation_id(),
            Self::Ddd(adapter) => adapter.installation_id(),
        }
    }

    fn packages(&self) -> Vec<PairSummary> {
        match self {
            Self::Kh1(adapter) => adapter.packages(),
            Self::Recom(adapter) => adapter.packages(),
            Self::Kh2(adapter) => adapter.packages(),
            Self::Bbs(adapter) => adapter.packages(),
            Self::Ddd(adapter) => adapter.packages(),
        }
    }

    fn inspect_asset(&self, base: &str) -> Result<moogle_formats_pc_package::Bundle> {
        match self {
            Self::Kh1(adapter) => Ok(adapter.inspect_asset(base)?),
            Self::Recom(adapter) => Ok(adapter.inspect_asset(base)?),
            Self::Kh2(adapter) => Ok(adapter.inspect_asset(base)?),
            Self::Bbs(adapter) => Ok(adapter.inspect_asset(base)?),
            Self::Ddd(adapter) => Ok(adapter.inspect_asset(base)?),
        }
    }

    fn inspect_decoded_asset(&self, base: &str) -> Result<DecodedAssetSummary> {
        let mut observer = |_| true;
        match self {
            Self::Kh1(adapter) => Ok(adapter.inspect_decoded_asset(base, &mut observer)?),
            Self::Recom(adapter) => Ok(adapter.inspect_decoded_asset(base, &mut observer)?),
            Self::Kh2(adapter) => Ok(adapter.inspect_decoded_asset(base, &mut observer)?),
            Self::Bbs(adapter) => Ok(adapter.inspect_decoded_asset(base, &mut observer)?),
            Self::Ddd(adapter) => Ok(adapter.inspect_decoded_asset(base, &mut observer)?),
        }
    }

    fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut moogle_adapter_kh1_pc::Observer<'_>,
    ) -> Result<PreparedPcHdBuild> {
        match self {
            Self::Kh1(adapter) => Ok(adapter.prepare(plan, content, parent, observer)?),
            Self::Recom(adapter) => Ok(adapter.prepare(plan, content, parent, observer)?),
            Self::Kh2(adapter) => Ok(adapter.prepare(plan, content, parent, observer)?),
            Self::Bbs(adapter) => Ok(adapter.prepare(plan, content, parent, observer)?),
            Self::Ddd(adapter) => Ok(adapter.prepare(plan, content, parent, observer)?),
        }
    }
}

pub fn inspect(root: &Path, language: &str, asset: Option<&str>) -> Result<()> {
    inspect_game(GAME, "KINGDOM HEARTS FINAL MIX", root, language, asset)
}

pub fn inspect_kh2(root: &Path, language: &str, asset: Option<&str>) -> Result<()> {
    inspect_game(
        KH2_GAME,
        "KINGDOM HEARTS II FINAL MIX",
        root,
        language,
        asset,
    )
}

pub fn inspect_recom(root: &Path, language: &str, asset: Option<&str>) -> Result<()> {
    inspect_game(RECOM_GAME, "Re:Chain of Memories", root, language, asset)
}

pub fn inspect_bbs(root: &Path, language: &str, asset: Option<&str>) -> Result<()> {
    inspect_game(BBS_GAME, "Birth by Sleep FINAL MIX", root, language, asset)
}

pub fn inspect_ddd(root: &Path, language: &str, asset: Option<&str>) -> Result<()> {
    inspect_game(DDD_GAME, "Dream Drop Distance HD", root, language, asset)
}

fn inspect_game(
    game: &str,
    display_name: &str,
    root: &Path,
    language: &str,
    asset: Option<&str>,
) -> Result<()> {
    let adapter = Adapter::open(game, root, language)?;
    println!("{display_name} — read-only package inspection");
    println!("Observed fingerprint: {}", adapter.fingerprint());
    for pair in adapter.packages() {
        println!(
            "{}: {} indexed bundles, {} stored bytes",
            pair.path.display(),
            pair.bundles,
            pair.package_bytes
        );
    }
    if let Some(base) = asset {
        let bundle = adapter.inspect_asset(base)?;
        let decoded = adapter.inspect_decoded_asset(base)?;
        println!(
            "{base}: {} decoded bytes; storage code {}; SHA-256 {}",
            decoded.decoded_bytes, decoded.storage_code, decoded.sha256
        );
        println!("{} remastered entries", bundle.sections.len());
        for section in bundle.sections {
            println!(
                "  {} — {} decoded bytes; {} stored bytes; storage code {}",
                section.name, section.decoded_size, section.stored_size, section.storage_code
            );
        }
    }
    println!("No game files changed. Inspection is not a supported-build certification.");
    Ok(())
}

struct PackageContent(ModPackage);
impl ContentProvider for PackageContent {
    fn copy_to(
        &self,
        content: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        self.0
            .copy_content_to(content, writer)
            .map_err(|e| AdapterError::Other(e.to_string()))
    }
}

pub fn check_mod(
    package: &Path,
    root: &Path,
    language: &str,
    variant: &str,
    parent: &Path,
) -> Result<()> {
    check_game_mod(
        GAME,
        "KH1 PC 1.5+2.5",
        package,
        root,
        language,
        variant,
        parent,
    )
}

pub fn check_kh2_mod(
    package: &Path,
    root: &Path,
    language: &str,
    variant: &str,
    parent: &Path,
) -> Result<()> {
    check_game_mod(
        KH2_GAME,
        "KH2 PC 1.5+2.5",
        package,
        root,
        language,
        variant,
        parent,
    )
}

pub fn check_recom_mod(
    package: &Path,
    root: &Path,
    language: &str,
    variant: &str,
    parent: &Path,
) -> Result<()> {
    check_game_mod(
        RECOM_GAME,
        "Re:Chain of Memories PC 1.5+2.5",
        package,
        root,
        language,
        variant,
        parent,
    )
}

pub fn check_bbs_mod(
    package: &Path,
    root: &Path,
    language: &str,
    variant: &str,
    parent: &Path,
) -> Result<()> {
    check_game_mod(
        BBS_GAME,
        "Birth by Sleep PC 1.5+2.5",
        package,
        root,
        language,
        variant,
        parent,
    )
}

pub fn check_ddd_mod(
    package: &Path,
    root: &Path,
    language: &str,
    variant: &str,
    parent: &Path,
) -> Result<()> {
    check_game_mod(
        DDD_GAME,
        "Dream Drop Distance PC 2.8",
        package,
        root,
        language,
        variant,
        parent,
    )
}

fn check_game_mod(
    game: &str,
    target_name: &str,
    package: &Path,
    root: &Path,
    language: &str,
    variant: &str,
    parent: &Path,
) -> Result<()> {
    let package = ModPackage::open(package, &PackageLimits::default())?;
    if !package.manifest().dependencies.is_empty() {
        return Err("Use profile resolution for packages with dependencies".into());
    }
    let selected = package
        .manifest()
        .variants
        .iter()
        .find(|v| v.id == variant)
        .ok_or("Variant not found")?;
    let edition = if game == DDD_GAME {
        DDD_EDITION
    } else {
        EDITION
    };
    if !selected.games.iter().any(|g| g.as_str() == game)
        || (!selected.editions.is_empty()
            && !selected.editions.iter().any(|e| e.as_str() == edition))
    {
        return Err(format!("Variant does not target {target_name}").into());
    }
    if !selected.stores.is_empty() {
        return Err("Store-restricted variants require store-aware profile validation".into());
    }
    let mut last = Instant::now() - Duration::from_secs(1);
    let mut report = |event: moogle_adapter_kh1_pc::BuildEvent| {
        if last.elapsed() >= Duration::from_secs(1) {
            eprintln!(
                "{}: {} / {} bytes or entries",
                event.phase, event.completed, event.total
            );
            last = Instant::now();
        }
        true
    };
    let adapter = Adapter::open(game, root, language)?;
    if !selected.builds.is_empty() && !selected.builds.iter().any(|b| b == adapter.fingerprint()) {
        return Err("Variant does not match the observed build fingerprint".into());
    }
    let plan = PatchPlan::new(
        adapter.installation_id(),
        selected
            .operations
            .iter()
            .map(|op| PatchOperation {
                source_mod: package.manifest().id.clone(),
                target: op.target(),
                action: op.action(&package.manifest().id),
            })
            .collect(),
    )?;
    let prepared = adapter.prepare(&plan, &PackageContent(package), parent, &mut report)?;
    println!(
        "Dry run passed: {} staged files structurally validated.",
        prepared.build().changes.len()
    );
    for change in &prepared.build().changes {
        println!("  {}", change.destination.as_path().display());
    }
    drop(prepared);
    println!("Temporary staging removed. No game files changed; nothing installed or launched.");
    Ok(())
}
