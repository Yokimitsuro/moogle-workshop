//! Profiles of the Unreal games: each mod is a file that is added to the game.

use moogle_adapter_unreal_pak::UnrealPakAdapter;

use super::install::{find_installed, install, key_of, restore_previous, verify};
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
    let (plan, packages) = request.plan(target, adapter.fingerprint())?;
    let key = key_of(&(
        "unreal-pak-selection-v1",
        request.root.canonicalize().explain()?,
        target.profile,
        target.game,
        target.edition,
        adapter.executable_digest(),
        plan.operations(),
    ))?;
    if let Some((installer, id)) = find_installed(request.root, key)? {
        verify(&installer, id, job)?;
        before_write()?;
        return Ok(Preparation::Ready);
    }
    // All the files can be in options that are off.
    if plan.operations().is_empty() {
        restore_previous(request, before_write)?;
        return Ok(Preparation::Ready);
    }
    adapter
        .validate_plan(&plan, &mut |event| job.build_event(event))
        .explain()?;
    restore_previous(request, before_write)?;
    let built = open()?
        .prepare(&plan, &packages, request.stage, &mut |event| {
            job.build_event(event)
        })
        .explain()?;
    install(request, key, built.build(), before_write, |observer| {
        built.install(&mut |event| job.build_event(event), observer)
    })?;
    Ok(Preparation::Ready)
}
