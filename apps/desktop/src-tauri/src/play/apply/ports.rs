//! Profiles of the games whose mods are loose files: the PC ports of 358/2 Days and coded, and
//! Melody of Memory.

use moogle_adapter_ports::{DaysMods, LooseFilesAdapter, ModFolder, fingerprint, read_plan};
use moogle_domain::Digest;
use moogle_product_catalog::DAYS_PORT;

use super::install::{find_installed, install, key_of, restore_previous};
use super::{BeforeWrite, Preparation, Request, Target};
use crate::play::approved_code::{ExternalCode, Review, mod_libraries};
use crate::play::{Explain, Result};

pub(super) fn apply(
    request: &Request<'_>,
    target: &Target<'_>,
    before_write: &mut BeforeWrite<'_>,
) -> Result<Preparation> {
    if target.game == DAYS_PORT {
        apply_days(request, target, before_write)
    } else {
        apply_files(request, target, before_write)
    }
}

fn apply_days(
    request: &Request<'_>,
    target: &Target<'_>,
    before_write: &mut BeforeWrite<'_>,
) -> Result<Preparation> {
    let job = request.job;
    let version = fingerprint(target.game, request.root, &mut |event| {
        job.build_event(event)
    });
    let (plan, packages) = request.plan(target, &version.explain()?)?;
    let mods = read_plan(&plan).explain()?;
    let code = match review(request, target, &mods)? {
        Ok(code) => code,
        Err(consent) => return Ok(consent),
    };
    let game = DaysMods::at(request.root).explain()?;
    let prepared = game
        .prepare(mods, &packages, &mut |event| job.files_event(event))
        .explain()?;
    before_write()?;
    if !job.report("checking", 0, 0) {
        return Err("Installation cancelled; the game will not start.".into());
    }
    let library = &request.library.packages;
    game.install(&prepared, target.folder_mods, &|id| {
        library
            .iter()
            .any(|package| package.key.mod_id.as_str() == id)
    })
    .explain()?;
    if let Some(approved) = request.approved
        && !code.is_empty()
    {
        // The game is ready. If this fails, the person is asked again next time.
        let _ = approved.remember(&code);
    }
    Ok(Preparation::Ready)
}

/// The accepted libraries, or what the person must accept.
fn review(
    request: &Request<'_>,
    target: &Target<'_>,
    mods: &[ModFolder],
) -> Result<std::result::Result<Vec<ExternalCode>, Preparation>> {
    let libraries = mods.iter().flat_map(ModFolder::libraries);
    let libraries = libraries.collect::<Vec<_>>();
    let code = mod_libraries(target.game, &libraries, request.library);
    let review = Review::new(&code, request.approved);
    let key = key_of(&("port-code-v1", target.profile, &libraries))?.to_string();
    if code.is_empty() || review.approved || request.consent == Some(key.as_str()) {
        return Ok(Ok(code));
    }
    Ok(Err(Preparation::LuaConsent {
        key,
        version: String::new(),
        panacea_version: None,
        install_panacea: false,
        mods: review.mods,
        loader_changed: false,
        // The game loads them on its own.
        existing_runtime: true,
        replacement_files: Vec::new(),
    }))
}

fn apply_files(
    request: &Request<'_>,
    target: &Target<'_>,
    before_write: &mut BeforeWrite<'_>,
) -> Result<Preparation> {
    let job = request.job;
    let adapter = LooseFilesAdapter::open(
        target.game,
        request.root,
        target.installation,
        &mut |event| job.build_event(event),
    )
    .explain()?;
    let (plan, packages) = request.plan(target, adapter.fingerprint())?;
    let key = key_of(&(
        "port-selection-v1",
        request.root.canonicalize().explain()?,
        target.profile,
        target.game,
        plan.operations(),
    ))?;
    if is_installed(request, key)? {
        before_write()?;
        return Ok(Preparation::Ready);
    }
    // This must fail before the current profile is taken out.
    adapter.validate_plan(&plan).explain()?;
    restore_previous(request, before_write)?;
    let prepared = adapter
        .prepare(&plan, &packages, request.stage, &mut |event| {
            job.files_event(event)
        })
        .explain()?;
    if !prepared.build().changes.is_empty() {
        install(request, key, prepared.build(), before_write, |observer| {
            prepared.install(observer)
        })?;
    }
    Ok(Preparation::Ready)
}

/// The game has this profile, and nothing changed its files. An update of the game does.
fn is_installed(request: &Request<'_>, key: Digest) -> Result<bool> {
    let job = request.job;
    let Some((mut installer, id)) = find_installed(request.root, key)? else {
        return Ok(false);
    };
    installer.set_shared_files(moogle_adapter_ports::shared_file);
    let (entries, total) = installer.estimated_verify_work(id).explain()?;
    job.begin_work(entries, total);
    let inspection = installer
        .inspect_committed(id, &mut |event| job.event(event))
        .explain()?;
    job.report_terminal("verified");
    Ok(inspection.intact)
}
