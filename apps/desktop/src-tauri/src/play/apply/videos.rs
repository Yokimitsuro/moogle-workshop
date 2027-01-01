//! The videos of the collections. They are very large and have their own record, so they are not
//! copied again when other mods of the profile change.

use moogle_adapter_pc::{Video, video_path};
use moogle_adapter_ports::{LooseFiles, shared_file};
use moogle_domain::PatchPlan;
use moogle_profile_planner::ProfilePackages;
use moogle_transaction::{FileInstaller, InstallerScope};

use super::install::{install, is_installed, key_of, restore_previous};
use super::{BeforeWrite, Request, Target};
use crate::play::status::installed;
use crate::play::{Explain, Result};

const VIDEOS: InstallerScope = InstallerScope::Videos;

/// Puts the videos of the profile in the place of the ones of the game, which are kept.
pub(super) fn apply(
    request: &Request<'_>,
    target: &Target<'_>,
    videos: &[Video],
    packages: &ProfilePackages,
    before_write: &mut BeforeWrite<'_>,
) -> Result<()> {
    let job = request.job;
    let current = installed(request.root, VIDEOS)?;
    if videos.is_empty() {
        let mut files = current.iter().flat_map(|transaction| &transaction.files);
        // The ones of another game of the collection can stay.
        if files.any(|file| video_path(target.game, &file.replace('\\', "/")).is_some()) {
            restore_previous(request, VIDEOS, before_write)?;
        }
        return Ok(());
    }
    let files = videos
        .iter()
        .map(|video| (&video.destination, video.content.digest));
    let key = key_of(&(
        "pc-hd-videos-v1",
        request.root.canonicalize().explain()?,
        files.collect::<Vec<_>>(),
    ))?;
    if is_installed(request, VIDEOS, key, shared_file)? {
        return Ok(());
    }
    // They can take a while. The rest of the profile is already in the game.
    job.set_cancellable(true);
    if !current.is_empty() {
        // This must fail before the current ones are taken out.
        let is_video = |digest| videos.iter().any(|video| video.content.digest == digest);
        request.verify(packages, &is_video)?;
        restore_previous(request, VIDEOS, before_write)?;
    }
    let record = FileInstaller::open_existing_scoped(request.root, VIDEOS).explain()?;
    let installation = record.map_or(target.installation, |record| record.installation_id());
    let files = videos
        .iter()
        .map(|video| (video.destination.clone(), &video.content));
    let observer = &mut |event| job.files_event(event);
    let prepared = LooseFiles::find(request.root, files.collect(), observer)
        .and_then(|files| {
            let plan = PatchPlan::new(installation, Vec::new())
                .map_err(|_| moogle_adapter_ports::Error::Changed)?;
            files.prepare(VIDEOS, plan, packages, request.stage, observer)
        })
        .explain()?;
    install(
        request,
        (VIDEOS, key),
        prepared.build(),
        before_write,
        |observer| prepared.install(observer),
    )
}
