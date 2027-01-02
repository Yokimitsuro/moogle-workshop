//! Finds the collections of Epic, from its launcher or from Heroic. It does not change anything.

mod discovery;
mod heroic;
mod journal;
mod launch;
mod manifest;
mod report;

pub use discovery::{discover_epic, discover_epic_auto, epic_lists, system_epic_manifests};
pub use heroic::{HeroicError, heroic_command};
pub use launch::launch_address;
pub use report::{DiscoveryLimits, DiscoveryWarning, EpicDiscoveryReport, EpicProductInstallation};
