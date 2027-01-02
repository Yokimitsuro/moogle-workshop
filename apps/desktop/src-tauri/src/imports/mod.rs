//! Adds mods. Reading unknown files happens in hidden helper processes that can be
//! stopped at any time and never write to the library or the game.

pub(crate) mod commands;
mod dependencies;
mod helper;
pub(crate) mod jobs;
mod messages;
pub(crate) mod operations;
mod publish;
mod staging;
#[cfg(test)]
mod tests;
pub(crate) mod unreal_pak;
mod worker;

pub use helper::run_worker_if_requested;
pub use jobs::{Jobs, Pending};
pub(crate) use messages::{Output, Request};
pub use operations::{
    download, import, import_local, import_pak, inspect, inspect_archive, inspect_archive_url,
    inspect_pak, update,
};
pub(crate) use publish::publish_created;
pub use staging::cleanup_stale_staging;
pub(crate) use staging::{asset_session, remove_downloads, session};
pub(crate) use worker::worker;
