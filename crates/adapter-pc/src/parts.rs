//! Separates the changes of a profile by how they are installed.

use moogle_adapter_api::Observer;
use moogle_domain::PatchPlan;

use crate::adapter::PcAdapter;
use crate::error::Result;
use crate::lua_backend::{self, Overlay, Plugin, Script};

/// The changes of a profile.
pub struct PlanParts {
    /// All the changes that are not scripts or plugins.
    pub assets: PatchPlan,
    /// The assets that go inside the packages of the game.
    pub native: PatchPlan,
    /// The assets that Panacea loads from their own folder.
    pub overlays: Vec<Overlay>,
    pub scripts: Vec<Script>,
    pub plugins: Vec<Plugin>,
}

impl PlanParts {
    /// Panacea or LuaBackend must load some of the files.
    #[must_use]
    pub fn needs_runtime(&self) -> bool {
        !(self.scripts.is_empty() && self.plugins.is_empty() && self.overlays.is_empty())
    }
}

impl PcAdapter {
    /// See [`PcAdapter::partition_panacea_overlays`] for the two preferences.
    pub fn split_plan(
        &self,
        plan: &PatchPlan,
        prefer_direct_overlays: bool,
        prefer_structured_overlays: bool,
        observer: &mut Observer<'_>,
    ) -> Result<PlanParts> {
        let (assets, scripts, plugins) = lua_backend::partition(plan, self.game)?;
        let (native, overlays) = self.partition_panacea_overlays(
            &assets,
            prefer_direct_overlays,
            prefer_structured_overlays,
            observer,
        )?;
        Ok(PlanParts {
            assets,
            native,
            overlays,
            scripts,
            plugins,
        })
    }
}
