//! Finds the collections that the Epic launcher has installed. It does not change anything.

mod discovery;
mod launch;
mod manifest;
mod report;

pub use discovery::{discover_epic, discover_epic_auto, system_epic_manifests};
pub use launch::launch_address;
pub use report::{DiscoveryLimits, DiscoveryWarning, EpicDiscoveryReport, EpicProductInstallation};
