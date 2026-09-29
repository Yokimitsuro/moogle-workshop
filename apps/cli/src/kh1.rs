use moogle_adapter_api::{AdapterError, ContentProvider};
use moogle_adapter_kh1_pc::{
    BBS_GAME, BbsPcAdapter, DDD_EDITION, DDD_GAME, DddPcAdapter, DecodedAssetSummary, EDITION,
    GAME, KH2_GAME, Kh1PcAdapter, Kh2PcAdapter, OriginalAssetProvider, PairSummary,
    PreparedPcHdBuild, RECOM_GAME, RecomPcAdapter, lua_backend,
};
use moogle_domain::{ContentRef, Digest, InstallationId, PatchOperation, PatchPlan, ProfileId};
use moogle_library_store::LibraryStore;
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_profile_planner::{package_record, prepare_profile_plan};
use moogle_transaction::{FileInstaller, InstallControl, TransactionState};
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
        Self::open_with_id(game, root, language, InstallationId::new())
    }

    fn open_with_id(
        game: &str,
        root: &Path,
        language: &str,
        installation: InstallationId,
    ) -> Result<Self> {
        match game {
            GAME => Ok(Self::Kh1(Kh1PcAdapter::open(
                root,
                language,
                installation,
                &mut |_| true,
            )?)),
            RECOM_GAME => Ok(Self::Recom(RecomPcAdapter::open(
                root,
                language,
                installation,
                &mut |_| true,
            )?)),
            KH2_GAME => Ok(Self::Kh2(Kh2PcAdapter::open(
                root,
                language,
                installation,
                &mut |_| true,
            )?)),
            BBS_GAME => Ok(Self::Bbs(BbsPcAdapter::open(
                root,
                language,
                installation,
                &mut |_| true,
            )?)),
            DDD_GAME => Ok(Self::Ddd(DddPcAdapter::open(
                root,
                language,
                installation,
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

    fn validate_plan(&self, plan: &PatchPlan) -> Result<()> {
        match self {
            Self::Kh1(adapter) => adapter.validate_plan(plan, &mut |_| true)?,
            Self::Recom(adapter) => adapter.validate_plan(plan, &mut |_| true)?,
            Self::Kh2(adapter) => adapter.validate_plan(plan, &mut |_| true)?,
            Self::Bbs(adapter) => adapter.validate_plan(plan, &mut |_| true)?,
            Self::Ddd(adapter) => adapter.validate_plan(plan, &mut |_| true)?,
        }
        Ok(())
    }

    fn original_assets(&self) -> &dyn OriginalAssetProvider {
        match self {
            Self::Kh1(adapter) => adapter,
            Self::Recom(adapter) => adapter,
            Self::Kh2(adapter) => adapter,
            Self::Bbs(adapter) => adapter,
            Self::Ddd(adapter) => adapter,
        }
    }

    fn partition_panacea_overlays(
        &self,
        plan: &PatchPlan,
        prefer_structured_overlays: bool,
    ) -> Result<(PatchPlan, Vec<lua_backend::Overlay>)> {
        let result = match self {
            Self::Kh1(adapter) => adapter.partition_panacea_overlays(
                plan,
                true,
                prefer_structured_overlays,
                &mut |_| true,
            ),
            Self::Recom(adapter) => adapter.partition_panacea_overlays(
                plan,
                true,
                prefer_structured_overlays,
                &mut |_| true,
            ),
            Self::Kh2(adapter) => adapter.partition_panacea_overlays(
                plan,
                true,
                prefer_structured_overlays,
                &mut |_| true,
            ),
            Self::Bbs(adapter) => adapter.partition_panacea_overlays(
                plan,
                true,
                prefer_structured_overlays,
                &mut |_| true,
            ),
            Self::Ddd(adapter) => adapter.partition_panacea_overlays(
                plan,
                true,
                prefer_structured_overlays,
                &mut |_| true,
            ),
        }?;
        Ok(result)
    }
}

pub fn audit_profile(
    library_path: &Path,
    profile_id: &str,
    root: &Path,
    language: &str,
) -> Result<()> {
    let library = LibraryStore::new(library_path.to_path_buf())?.load()?;
    let profile_id = profile_id.parse::<ProfileId>()?;
    let profile = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .ok_or("Profile not found")?;
    let game = profile
        .game
        .as_ref()
        .map(|game| game.as_str())
        .ok_or("Legacy collection-wide profiles cannot be audited")?;
    let installation = InstallationId::new();
    let adapter = Adapter::open_with_id(game, root, language, installation)?;
    let prepared = prepare_profile_plan(
        &library,
        profile_id,
        installation,
        &PackageLimits::default(),
    )?;
    let outcome = prepared
        .outcome
        .ok_or("Profile has blocking dependency or conflict issues")?;

    for selection in &prepared.resolution.ordered {
        let record = library
            .packages
            .iter()
            .find(|record| record.key == selection.package)
            .ok_or("Resolved package missing")?;
        let package = ModPackage::open(&record.path, &PackageLimits::default())?;
        if package_record(&package) != *record {
            return Err("Package changed since import".into());
        }
        let variant = package
            .manifest()
            .variants
            .iter()
            .find(|variant| variant.id == selection.variant_id)
            .ok_or("Variant missing")?;
        if !variant.stores.is_empty() {
            return Err("Store-restricted mods require verified store evidence".into());
        }
        if !variant.builds.is_empty()
            && !variant
                .builds
                .iter()
                .any(|build| build == adapter.fingerprint())
        {
            return Err("Mod does not match this installation fingerprint".into());
        }
    }

    let planned = outcome.plan.operations().len();
    let legacy_container_snapshot = has_managed_container_snapshot(root)?;
    let (assets, scripts, plugins) = lua_backend::partition(&outcome.plan, game)?;
    let (native, overlays) =
        adapter.partition_panacea_overlays(&assets, !legacy_container_snapshot)?;
    adapter.validate_plan(&native)?;

    println!("Profile audit — read only");
    println!("Game: {game}");
    println!("Verified packages: {}", prepared.verified_packages);
    println!("Planned operations: {planned}");
    println!("Managed overlays: {}", overlays.len());
    println!("Runtime scripts: {}", scripts.len());
    println!("Managed runtime files: {}", plugins.len());
    println!("Legacy container snapshot: {legacy_container_snapshot}");
    println!("Native container operations: {}", native.operations().len());
    if native.operations().is_empty() {
        println!("Container rebuilds required: no");
    } else {
        println!("Container rebuilds required: yes");
    }
    if scripts.is_empty() && plugins.is_empty() && overlays.is_empty() {
        println!("Runtime required: no");
    } else {
        let managed = verified_managed_entries(root)?;
        let runtime = lua_backend::inspect_installation_with_overlays(
            root,
            &managed,
            game,
            !scripts.is_empty(),
            &plugins,
            &overlays,
            &mut |_| true,
        )?;
        println!("Runtime required: yes");
        println!("Runtime mode: {}", runtime_mode(&runtime));
        println!(
            "Existing runtime reusable: {}",
            yes_no(runtime.reuses_existing_runtime())
        );
        println!(
            "Panacea installation required: {}",
            yes_no(runtime.requires_panacea_install())
        );
        println!(
            "Runtime files requiring backup: {}",
            runtime.replacement_files().len()
        );
        println!(
            "Profile cache required: {}",
            yes_no(runtime.uses_profile_cache())
        );
    }
    println!("No game or library files changed.");
    Ok(())
}

fn verified_managed_entries(root: &Path) -> Result<Vec<(String, Option<Digest>)>> {
    let Some(installer) = FileInstaller::open_existing(root)? else {
        return Ok(Vec::new());
    };
    let journals = installer
        .transactions()?
        .into_iter()
        .filter(|journal| journal.state() == TransactionState::Committed)
        .collect::<Vec<_>>();
    let mut managed = Vec::new();
    for journal in journals {
        installer.verify_committed(journal.id, &mut |_| InstallControl::Continue)?;
        managed.extend(journal.entries.into_iter().map(|entry| {
            (
                entry.destination.as_path().to_string_lossy().into_owned(),
                entry.original_digest,
            )
        }));
    }
    Ok(managed)
}

fn runtime_mode(runtime: &lua_backend::LoaderState) -> &'static str {
    if runtime.reuses_existing_runtime() {
        "reuse existing Panacea runtime"
    } else if runtime.requires_panacea_install() {
        "install managed Panacea runtime"
    } else {
        "install managed standalone Lua runtime"
    }
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn has_managed_container_snapshot(root: &Path) -> Result<bool> {
    let Some(installer) = FileInstaller::open_existing(root)? else {
        return Ok(false);
    };
    Ok(installer
        .transactions()?
        .into_iter()
        .filter(|journal| journal.state() != TransactionState::RolledBack)
        .flat_map(|journal| journal.entries)
        .any(|entry| {
            entry
                .destination
                .as_path()
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    extension.eq_ignore_ascii_case("hed") || extension.eq_ignore_ascii_case("pkg")
                })
        }))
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

struct ProfileContent(Vec<ModPackage>);
impl ContentProvider for ProfileContent {
    fn copy_to(
        &self,
        content: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        self.0
            .iter()
            .find(|package| package.manifest().id == content.package)
            .ok_or_else(|| AdapterError::Other("Resolved package missing".into()))?
            .copy_content_to(content, writer)
            .map_err(|error| AdapterError::Other(error.to_string()))
    }
}

pub fn check_profile(
    library_path: &Path,
    profile_id: &str,
    root: &Path,
    language: &str,
    staging_parent: &Path,
) -> Result<()> {
    let library = LibraryStore::new(library_path.to_path_buf())?.load()?;
    let profile_id = profile_id.parse::<ProfileId>()?;
    let profile = library
        .profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .ok_or("Profile not found")?;
    let game = profile
        .game
        .as_ref()
        .map(|game| game.as_str())
        .ok_or("Legacy collection-wide profiles cannot be checked")?;
    let installation = InstallationId::new();
    let adapter = Adapter::open_with_id(game, root, language, installation)?;
    let prepared = prepare_profile_plan(
        &library,
        profile_id,
        installation,
        &PackageLimits::default(),
    )?;
    let outcome = prepared
        .outcome
        .ok_or("Profile has blocking dependency or conflict issues")?;

    let mut packages = Vec::with_capacity(prepared.resolution.ordered.len());
    for selection in &prepared.resolution.ordered {
        let record = library
            .packages
            .iter()
            .find(|record| record.key == selection.package)
            .ok_or("Resolved package missing")?;
        let package = ModPackage::open(&record.path, &PackageLimits::default())?;
        if package_record(&package) != *record {
            return Err("Package changed since import".into());
        }
        let variant = package
            .manifest()
            .variants
            .iter()
            .find(|variant| variant.id == selection.variant_id)
            .ok_or("Variant missing")?;
        if !variant.stores.is_empty() {
            return Err("Store-restricted mods require verified store evidence".into());
        }
        if !variant.builds.is_empty()
            && !variant
                .builds
                .iter()
                .any(|build| build == adapter.fingerprint())
        {
            return Err("Mod does not match this installation fingerprint".into());
        }
        packages.push(package);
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
    let legacy_container_snapshot = has_managed_container_snapshot(root)?;
    let (assets, scripts, plugins) = lua_backend::partition(&outcome.plan, game)?;
    let (native, overlays) =
        adapter.partition_panacea_overlays(&assets, !legacy_container_snapshot)?;
    adapter.validate_plan(&native)?;
    let content = ProfileContent(packages);

    if !scripts.is_empty() || !plugins.is_empty() || !overlays.is_empty() {
        let managed = verified_managed_entries(root)?;
        let runtime = lua_backend::inspect_installation_with_overlays(
            root,
            &managed,
            game,
            !scripts.is_empty(),
            &plugins,
            &overlays,
            &mut report,
        )?;
        drop(lua_backend::BackendFiles::prepare_existing_with_overlays(
            root,
            game,
            lua_backend::BackendInputs::new(&scripts, &plugins, &overlays)
                .with_originals(adapter.original_assets()),
            &content,
            &mut report,
        )?);
        println!("Runtime mode: {}", runtime_mode(&runtime));
    }

    let materialized = adapter.prepare(&native, &content, staging_parent, &mut report)?;
    println!("Profile dry run passed — read only");
    println!("Game: {game}");
    println!("Verified packages: {}", prepared.verified_packages);
    println!("Planned operations: {}", outcome.plan.operations().len());
    println!(
        "Native staged files: {}",
        materialized.build().changes.len()
    );
    println!("Managed overlays: {}", overlays.len());
    println!("Runtime scripts: {}", scripts.len());
    println!("Managed runtime files: {}", plugins.len());
    drop(materialized);
    println!(
        "Temporary staging removed. No runtime was downloaded or executed; no game or library files changed, installed or launched."
    );
    Ok(())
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
    let (asset_plan, scripts, plugins) = lua_backend::partition(&plan, game)?;
    let legacy_container_snapshot = has_managed_container_snapshot(root)?;
    let (native, overlays) =
        adapter.partition_panacea_overlays(&asset_plan, !legacy_container_snapshot)?;
    adapter.validate_plan(&native)?;

    let content = PackageContent(package);
    if !scripts.is_empty() || !plugins.is_empty() || !overlays.is_empty() {
        // Validate every runtime payload and fully materialize overlays in an
        // isolated temporary workspace. This deliberately does not inspect,
        // download, install or execute a native runtime.
        drop(lua_backend::BackendFiles::prepare_existing_with_overlays(
            root,
            game,
            lua_backend::BackendInputs::new(&scripts, &plugins, &overlays)
                .with_originals(adapter.original_assets()),
            &content,
            &mut report,
        )?);
    }
    let prepared = adapter.prepare(&native, &content, parent, &mut report)?;
    println!(
        "Dry run passed: {} native files, {} data overlays, {} Lua scripts and {} runtime files structurally validated.",
        prepared.build().changes.len(),
        overlays.len(),
        scripts.len(),
        plugins.len(),
    );
    for change in &prepared.build().changes {
        println!("  {}", change.destination.as_path().display());
    }
    drop(prepared);
    println!(
        "Temporary staging removed. No runtime was downloaded or executed; no game files changed, installed or launched."
    );
    Ok(())
}
