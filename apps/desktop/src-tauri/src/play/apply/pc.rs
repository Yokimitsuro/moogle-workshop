//! Profiles of the PC collections. The files go inside the packages of the game or in a
//! folder that Panacea reads.

use moogle_adapter_pc::lua_backend::{self, BackendFiles, LoaderState, Overlay};
use moogle_adapter_pc::{Error, InstalledFiles, PcAdapter, PlanParts, has_changed_packages};
use moogle_adapter_pc::{inspect_installed, open_installer, video_path};
use moogle_domain::{AssetTarget, Digest, PatchAction, PatchOperation, PatchPlan};
use moogle_external_tools::panacea;
use moogle_library::ModLibrary;
use moogle_profile_planner::ProfilePackages;
use moogle_transaction::TransactionState;
use std::path::Path;

use super::install::{PROFILES, find_installed, install, key_of, restore_previous, verify};
use super::{BeforeWrite, Preparation, Request, Target, videos};
use crate::downloads;
use crate::play::approved_code::{ExternalCode, Review, external_code};
use crate::play::{Explain, Result};

pub(super) fn apply(
    request: &Request<'_>,
    target: &Target<'_>,
    before_write: &mut BeforeWrite<'_>,
) -> Result<Preparation> {
    // Files that are made from the original ones cannot be made from changed packages.
    let has_changes = has_changed_packages(request.root).explain()?;
    let mut selection = Selection::read(request, target, !has_changes)?;
    if selection.is_installed()? {
        before_write()?;
        selection.apply_videos(before_write)?;
        return Ok(Preparation::Ready);
    }
    // These must fail before the current profile is taken out.
    selection.verify_mods()?;
    if let Err(error) = selection.validate() {
        let works_with_originals =
            has_changes && Selection::read(request, target, true)?.validate().is_ok();
        if !works_with_originals {
            return Err(error);
        }
        restore_previous(request, PROFILES, before_write)?;
        selection = Selection::read(request, target, true)?;
        selection.validate()?;
    }
    let mut code = Vec::new();
    let mut runtime = None;
    if let Some(loader) = &selection.loader {
        code = match selection.review(loader) {
            Ok(code) => code,
            Err(consent) => return Ok(consent),
        };
        runtime = Some((selection.runtime_files(loader)?, loader));
    }
    restore_previous(request, PROFILES, before_write)?;
    selection.install(runtime, before_write)?;
    selection.apply_videos(before_write)?;
    if let Some(approved) = request.approved
        && !code.is_empty()
    {
        // The game is ready. If this fails, the person is asked again next time.
        let _ = approved.remember(&code);
    }
    Ok(Preparation::Ready)
}

/// A checked profile.
struct Selection<'a> {
    request: &'a Request<'a>,
    target: &'a Target<'a>,
    adapter: PcAdapter,
    parts: PlanParts,
    packages: ProfilePackages,
    /// Panacea or LuaBackend, if the profile needs them.
    loader: Option<LoaderState>,
    installed: InstalledFiles,
    key: Digest,
    /// The folder of the files for Panacea.
    cache: &'a Path,
    cache_key: Digest,
}

fn open_adapter(request: &Request<'_>, target: &Target<'_>) -> Result<PcAdapter> {
    PcAdapter::open(
        target.game,
        request.root,
        target.installation,
        &mut |event| request.job.build_event(event),
    )
    .explain()
}

impl<'a> Selection<'a> {
    fn read(
        request: &'a Request<'a>,
        target: &'a Target<'a>,
        has_original_packages: bool,
    ) -> Result<Self> {
        let job = request.job;
        let direct = request.prefer_direct_overlays;
        let adapter = open_adapter(request, target)?;
        let (plan, packages) = request.read_plan(target, adapter.fingerprint())?;
        let structured = direct && has_original_packages;
        let parts = adapter
            .split_plan(&plan, direct, structured, &mut |event| {
                job.build_event(event)
            })
            .map_err(|error| name_the_mod(&error, &plan, request.library))?;
        let mut installed = InstalledFiles::default();
        let mut loader = None;
        if parts.needs_runtime() {
            installed = check_installed_files(request)?;
            let state = lua_backend::inspect_installation(
                request.root,
                &installed.originals,
                target.game,
                &parts.runtime_inputs(),
                &mut |event| job.build_event(event),
            );
            loader = Some(state.explain()?);
        }
        Ok(Self {
            key: selection_key(request, target, &adapter, &plan, loader.as_ref())?,
            cache_key: cache_key(target, &adapter, &parts)?,
            request,
            target,
            adapter,
            parts,
            packages,
            loader,
            installed,
            cache: &request.prepared.current,
        })
    }

    /// Reads the files of the mods. The videos are checked when they are copied.
    fn verify_mods(&self) -> Result<()> {
        let videos = self.parts.videos.iter();
        let videos = videos.map(|video| video.content.digest);
        let videos = videos.collect::<Vec<_>>();
        let is_used = |digest| !videos.contains(&digest);
        self.request.verify(&self.packages, &is_used)
    }

    fn apply_videos(&self, before_write: &mut BeforeWrite<'_>) -> Result<()> {
        let videos = &self.parts.videos;
        videos::apply(
            self.request,
            self.target,
            videos,
            &self.packages,
            before_write,
        )
    }

    /// Fails if the game does not have a file that the profile changes.
    fn validate(&self) -> Result<()> {
        let plan = &self.parts.native;
        self.adapter
            .validate_plan(plan, &mut |event| self.request.job.build_event(event))
            .map_err(|error| name_the_mod(&error, plan, self.request.library))
    }

    /// The game already has this profile, and nobody has changed its files.
    fn is_installed(&self) -> Result<bool> {
        let job = self.request.job;
        if !self.installed.intact {
            return Ok(false);
        }
        let Some((installer, id)) = find_installed(self.request.root, PROFILES, self.key)? else {
            return Ok(false);
        };
        let Some(loader) = &self.loader else {
            verify(&installer, id, job)?;
            return Ok(true);
        };
        if !self.request.prefer_direct_overlays || !loader.uses_profile_cache() {
            return Ok(true);
        }
        let is_ready =
            lua_backend::verify_profile_cache(self.cache, self.cache_key, &mut |event| {
                job.build_event(event)
            })
            .explain()?;
        if !is_ready {
            job.report("rebuilding-profile-cache", 0, 0);
        }
        Ok(is_ready)
    }

    /// The accepted code, or what the person must accept.
    fn review(&self, loader: &LoaderState) -> std::result::Result<Vec<ExternalCode>, Preparation> {
        let install_panacea = loader.requires_panacea_install();
        if !self.parts.runs_code() && !install_panacea {
            return Ok(Vec::new());
        }
        let code = external_code(self.target.game, &self.parts, loader, self.request.library);
        let review = Review::new(&code, self.request.approved);
        let key = self.key.to_string();
        if review.approved || self.request.consent == Some(key.as_str()) {
            return Ok(code);
        }
        Err(Preparation::LuaConsent {
            key,
            version: lua_backend::VERSION.into(),
            panacea_version: install_panacea.then(|| panacea::VERSION.into()),
            install_panacea,
            mods: review.mods,
            loader_changed: review.loader_changed,
            existing_runtime: loader.reuses_existing_runtime(),
            replacement_files: loader.replacement_files(),
        })
    }

    /// Prepares the files that Panacea and LuaBackend load. It downloads them if they are not
    /// in the game.
    fn runtime_files(&self, loader: &LoaderState) -> Result<BackendFiles> {
        let job = self.request.job;
        let parts = &self.parts;
        let (root, game) = (self.request.root, self.target.game);
        let mut inputs = parts.runtime_inputs().with_originals(&self.adapter);
        if self.request.prefer_direct_overlays {
            inputs = inputs.with_profile_cache(self.cache, self.cache_key);
        }
        let observer = &mut |event| job.build_event(event);
        let downloads = self.request.stage.join("runtime-cache");
        let download_lua = || {
            downloads::lua_backend::load(&downloads, &mut |done, total| {
                job.report("downloading-lua", done, total)
            })
        };
        let files = if loader.requires_panacea_install() {
            let archive = downloads::panacea::load(&downloads, &mut |done, total| {
                job.report("downloading-panacea", done, total)
            })?;
            let panacea = panacea::decode_windows_x86_64(&archive).explain()?;
            let lua = inputs.needs_lua().then(download_lua).transpose()?;
            BackendFiles::prepare_managed_panacea(
                panacea,
                lua.as_deref(),
                root,
                game,
                inputs,
                &self.packages,
                observer,
            )
        } else if loader.reuses_existing_runtime() {
            BackendFiles::prepare_existing(root, game, inputs, &self.packages, observer)
        } else {
            BackendFiles::prepare(
                &download_lua()?,
                root,
                game,
                inputs,
                &self.packages,
                observer,
            )
        };
        files.explain()
    }

    fn install(
        &self,
        runtime: Option<(BackendFiles, &LoaderState)>,
        before_write: &mut BeforeWrite<'_>,
    ) -> Result<()> {
        let Self {
            request, target, ..
        } = self;
        let job = request.job;
        // The packages of the game are the original ones again.
        let adapter = open_adapter(request, target)?;
        let mut built = adapter
            .prepare(
                &self.parts.native,
                &self.packages,
                request.stage,
                &mut |event| job.build_event(event),
            )
            .explain()?;
        if let Some((files, loader)) = runtime {
            built = built
                .with_lua_backend(files, loader, &mut |event| job.build_event(event))
                .explain()?;
        }
        if built.build().changes.is_empty() {
            return Ok(());
        }
        install(
            request,
            (PROFILES, self.key),
            built.build(),
            before_write,
            |observer| built.install(&mut |event| job.build_event(event), observer),
        )?;
        if request.prefer_direct_overlays && self.cache.is_dir() {
            // Old files only take space. If this fails, the next change tries again.
            let _ = lua_backend::prune_profile_caches(self.cache);
        }
        Ok(())
    }
}

/// If a file cannot be used, the player needs to know which mod to turn off.
fn name_the_mod(error: &Error, plan: &PatchPlan, library: &ModLibrary) -> String {
    let (Error::Unsupported(file) | Error::Missing(file)) = error else {
        return error.to_string();
    };
    let is_it = |target: &AssetTarget| match target {
        AssetTarget::Path(path) | AssetTarget::PartitionedPath { path, .. } => {
            path.as_str() == file
        }
        AssetTarget::Opaque { .. } => false,
    };
    let uses_it = |operation: &&PatchOperation| {
        is_it(&operation.target)
            || matches!(&operation.action, PatchAction::CopyOriginal(source) if is_it(source))
    };
    let Some(operation) = plan.operations().iter().rev().find(uses_it) else {
        return error.to_string();
    };
    let name = library.mod_name(&operation.source_mod);
    format!("the mod '{name}' has a file that this game cannot use: {file}")
}

/// Reads all the files that the current profile put in the game.
fn check_installed_files(request: &Request<'_>) -> Result<InstalledFiles> {
    let job = request.job;
    let Some(installer) = open_installer(request.root).explain()? else {
        return Ok(InstalledFiles::default());
    };
    let mut committed = installer.transactions().explain()?;
    committed.retain(|journal| journal.state() == TransactionState::Committed);
    let (mut entries, mut total) = (0, 0);
    for journal in &committed {
        let (files, bytes) = installer.estimated_verify_work(journal.id).explain()?;
        entries += files;
        total += bytes;
    }
    if !committed.is_empty() {
        job.begin_work(entries, total);
    }
    let installed = inspect_installed(&installer, &mut |event| job.event(event)).explain()?;
    if !installed.originals.is_empty() {
        job.report_terminal("verified");
    }
    Ok(installed)
}

/// Everything that changes the prepared files. The settings that another mod manager can
/// write are not here.
fn cache_key(target: &Target<'_>, adapter: &PcAdapter, parts: &PlanParts) -> Result<Digest> {
    let overlays = &parts.overlays;
    let reads_original_files = overlays.iter().any(Overlay::reads_original_files);
    key_of(&(
        "pc-hd-profile-data-v1",
        target.game,
        parts.assets.operations(),
        parts.native.operations(),
        overlays
            .iter()
            .map(Overlay::destination)
            .collect::<Vec<_>>(),
        reads_original_files.then(|| adapter.fingerprint()),
        parts
            .plugins
            .iter()
            .map(|plugin| (&plugin.destination, &plugin.content))
            .collect::<Vec<_>>(),
    ))
}

/// It changes with the mods, their order, the options and the version of the game. It does
/// not change with the name of the profile, and the videos are not here.
fn selection_key(
    request: &Request<'_>,
    target: &Target<'_>,
    adapter: &PcAdapter,
    plan: &PatchPlan,
    loader: Option<&LoaderState>,
) -> Result<Digest> {
    let is_video = |operation: &&PatchOperation| {
        matches!(&operation.target, AssetTarget::Path(path)
            if video_path(target.game, path.as_str()).is_some())
    };
    let operations = plan.operations().iter();
    let operations = operations.filter(|operation| !is_video(operation));
    key_of(&(
        "pc-hd-selection-v12",
        lua_backend::ARCHIVE_SHA256,
        panacea::ARCHIVE_SHA256,
        loader.map(LoaderState::originals),
        loader.map(LoaderState::runtime_identity),
        request.root.canonicalize().explain()?,
        target.profile,
        target.game,
        target.edition,
        // Panacea has the address of this folder.
        request
            .prefer_direct_overlays
            .then_some(&request.prepared.current),
        adapter.language(),
        adapter.executable_digest(),
        operations.collect::<Vec<_>>(),
    ))
}
