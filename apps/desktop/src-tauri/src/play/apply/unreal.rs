//! Profiles of the Unreal games: files that are added to the game, and videos that replace its own.

use moogle_adapter_unreal_pak::UnrealPakAdapter;

use super::install::{PROFILES, install, is_installed, key_of, restore_previous};
use super::{BeforeWrite, Preparation, Request, Target};
use crate::play::{Explain, Result};

pub(super) fn apply(
    request: &Request<'_>,
    target: &Target<'_>,
    before_write: &mut BeforeWrite<'_>,
) -> Result<Preparation> {
    let job = request.job;
    let open = || {
        UnrealPakAdapter::open(
            target.game,
            request.root,
            target.installation,
            &mut |event| job.build_event(event),
        )
        .explain()
    };
    let adapter = open()?;
    let (plan, packages) = request.read_plan(target, adapter.fingerprint())?;
    let key = key_of(&(
        "unreal-pak-selection-v1",
        request.root.canonicalize().explain()?,
        target.profile,
        target.game,
        target.edition,
        adapter.executable_digest(),
        plan.operations(),
    ))?;
    if is_installed(
        request,
        PROFILES,
        key,
        moogle_adapter_unreal_pak::shared_file,
    )? {
        before_write()?;
        return Ok(Preparation::Ready);
    }
    // All the files can be in options that are off.
    if plan.operations().is_empty() {
        restore_previous(request, PROFILES, before_write)?;
        return Ok(Preparation::Ready);
    }
    // These must fail before the current profile is taken out.
    request.verify(&packages, &|_| true)?;
    adapter
        .validate_plan(&plan, &mut |event| job.build_event(event))
        .explain()?;
    restore_previous(request, PROFILES, before_write)?;
    let built = open()?
        .prepare(&plan, &packages, request.stage, &mut |event| {
            job.build_event(event)
        })
        .explain()?;
    // The game can already have all the videos.
    if !built.build().changes.is_empty() {
        install(
            request,
            (PROFILES, key),
            built.build(),
            before_write,
            |observer| built.install(&mut |event| job.build_event(event), observer),
        )?;
    }
    Ok(Preparation::Ready)
}
