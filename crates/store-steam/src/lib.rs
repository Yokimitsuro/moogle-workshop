//! Read-only discovery of installed Steam products.

mod catalog;
mod discovery;
mod roots;
mod update_guard;
pub use update_guard::ensure_installation_idle;

pub use catalog::{KH_STEAM_PRODUCTS, SteamProduct, product_by_app_id};
pub use discovery::{
    DiscoveryLimits, DiscoveryWarning, SteamDiscoveryReport, SteamProductInstallation,
    discover_steam,
};
pub use roots::{discover_steam_auto, system_steam_roots};
