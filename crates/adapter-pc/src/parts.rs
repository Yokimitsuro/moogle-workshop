//! Separates the changes of a profile by how they are installed.

use moogle_adapter_api::Observer;
use moogle_domain::PatchPlan;

use crate::adapter::PcAdapter;
use crate::error::Result;
use crate::lua_backend::{self, BackendInputs, Module, Overlay, Partition, Plugin, Script};
use crate::videos::Video;

/// The changes of a profile.
pub struct PlanParts {
    /// All the changes that are not code.
    pub assets: PatchPlan,
    /// The assets that go inside the packages of the game.
    pub native: PatchPlan,
    /// The assets that Panacea loads from their own folder.
    pub overlays: Vec<Overlay>,
    pub scripts: Vec<Script>,
    /// The files that the scripts load.
    pub modules: Vec<Module>,
    pub plugins: Vec<Plugin>,
    /// The videos of the game that change.
    pub videos: Vec<Video>,
}

impl PlanParts {
    /// Panacea or LuaBackend must load some of the files.
    #[must_use]
    pub fn needs_runtime(&self) -> bool {
        self.runs_code() || !self.overlays.is_empty()
    }

    /// The mods have files that run inside the game.
    #[must_use]
    pub fn runs_code(&self) -> bool {
        !(self.scripts.is_empty() && self.modules.is_empty() && self.plugins.is_empty())
    }

    /// What Panacea and LuaBackend have to load.
    #[must_use]
    pub fn runtime_inputs(&self) -> BackendInputs<'_> {
        BackendInputs::new(&self.scripts, &self.plugins, &self.overlays).with_modules(&self.modules)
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
        let Partition {
            assets,
            scripts,
            modules,
            plugins,
            videos,
        } = lua_backend::partition(plan, self.game)?;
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
            modules,
            plugins,
            videos: self.place_videos(videos)?,
        })
    }
}
