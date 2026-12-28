//! Finds the collections that Steam has installed. It does not change anything.

mod catalog;
mod discovery;
mod manifest;
mod report;
mod roots;
mod update_guard;

pub use catalog::{KH_STEAM_PRODUCTS, SteamProduct, product_by_app_id};
pub use discovery::discover_steam;
pub use report::{
    DiscoveryLimits, DiscoveryWarning, SteamDiscoveryReport, SteamProductInstallation,
};
pub use roots::{discover_steam_auto, system_steam_roots};
pub use update_guard::ensure_installation_idle;
