//! Finds the collections that Steam has installed. It does not change anything.

mod catalog;
mod discovery;
mod manifest;
mod proton;
mod report;
mod roots;
mod update_guard;

pub use catalog::{SteamProduct, product_by_app_id, steam_products};
pub use discovery::discover_steam;
pub use proton::{ProtonError, proton_command};
pub use report::{
    DiscoveryLimits, DiscoveryWarning, SteamDiscoveryReport, SteamProductInstallation,
};
pub use roots::{discover_steam_auto, steam_folders};
pub use update_guard::ensure_installation_idle;
