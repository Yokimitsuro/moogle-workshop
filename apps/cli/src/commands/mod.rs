//! What each command does.

mod check;
mod discover;
mod inspect;
mod package;
mod profile;
mod status;

use crate::Result;
use crate::arguments::Command;
use crate::games::{BBS, DDD, KH1, KH2, RECOM};

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::InspectKh1(options) => inspect::game(&KH1, &options),
        Command::InspectRecom(options) => inspect::game(&RECOM, &options),
        Command::InspectKh2(options) => inspect::game(&KH2, &options),
        Command::InspectBbs(options) => inspect::game(&BBS, &options),
        Command::InspectDdd(options) => inspect::game(&DDD, &options),
        Command::CheckKh1Mod(options) => check::package(&KH1, &options),
        Command::CheckRecomMod(options) => check::package(&RECOM, &options),
        Command::CheckKh2Mod(options) => check::package(&KH2, &options),
        Command::CheckBbsMod(options) => check::package(&BBS, &options),
        Command::CheckDddMod(options) => check::package(&DDD, &options),
        Command::AuditProfile(saved) => profile::audit(&saved),
        Command::CheckProfile {
            profile,
            staging_parent,
        } => profile::check(&profile, &staging_parent),
        Command::Status => {
            status::print();
            Ok(())
        }
        Command::Inspect { package } => package::inspect(&package),
        Command::Verify { package } => package::verify(&package),
        Command::Discover {
            steam_roots,
            epic_manifests,
        } => {
            discover::all(&steam_roots, &epic_manifests);
            Ok(())
        }
        Command::DiscoverSteam { roots } => {
            discover::steam(&roots);
            Ok(())
        }
        Command::ValidateInstallation { product, root } => discover::validate(&product, &root),
    }
}
