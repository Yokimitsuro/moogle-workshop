//! Read-only discovery of installed Steam products.

mod catalog;
mod discovery;

pub use catalog::{KH_STEAM_PRODUCTS, SteamProduct, product_by_app_id};
pub use discovery::{
    DiscoveryLimits, DiscoveryWarning, SteamDiscoveryReport, SteamProductInstallation,
    discover_steam,
};
