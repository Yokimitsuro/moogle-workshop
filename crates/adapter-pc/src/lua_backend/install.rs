//! Adds the runtime files to a prepared build.

use moogle_adapter_api::Observer;
use moogle_domain::Digest;
use moogle_transaction::StagedChange;
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::Write;

use super::backend_files::BackendFiles;
use super::configuration::{new_panacea_configuration_for, panacea_configuration_for};
use super::files::{
    LUA_BACKEND_SETTINGS, PANACEA_MOD_DIR, PANACEA_RUNTIME, PANACEA_SETTINGS, SCRIPT_DIR,
    copy_verified_file,
};
use super::loader::LoaderState;
use super::overlays::PreparedOverlay;
use crate::error::{Error, Result};
use crate::games::{BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME};
use crate::prepared::{PreparedBuild, relative};
use crate::progress::check;

impl PreparedBuild {
    /// Installs the reviewed files together with the packages. The files that we installed
    /// before must already be out. The ones of the cache stay there, and they do nothing until
    /// the settings that point to them are installed.
    pub fn with_lua_backend(
        mut self,
        mut files: BackendFiles,
        reviewed: &LoaderState,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        if !matches!(
            self.game,
            KH1_GAME | RECOM_GAME | KH2_GAME | BBS_GAME | DDD_GAME
        ) || files.game != self.game
        {
            return Err(Error::Unsupported(
                "LuaBackend configuration does not match the prepared game".into(),
            ));
        }
        if !reviewed.revalidate(&self.root, observer)? || !files.match_review(reviewed) {
            return Err(Error::Changed);
        }
        self.lua_review = Some(reviewed.clone());
        // The loose files are in this folder until they are copied.
        let _workspace = files.workspace.take();
        let overlays = self.stage_runtime(files, reviewed, observer)?;
        self.stage_overlays(overlays, reviewed, observer)?;
        self.validate(&self.build, observer)?;
        Ok(self)
    }

    /// Writes everything except the loose files, which it returns.
    fn stage_runtime(
        &mut self,
        files: BackendFiles,
        reviewed: &LoaderState,
        observer: &mut Observer<'_>,
    ) -> Result<Vec<PreparedOverlay>> {
        let mut staged: Vec<(String, Vec<u8>)> = Vec::new();
        if let Some(dll) = files.dll {
            staged.push((PANACEA_RUNTIME.into(), dll));
        }
        staged.extend(files.panacea);
        if reviewed.needs_lua {
            staged.push((LUA_BACKEND_SETTINGS.into(), files.config));
            staged.push((format!("{SCRIPT_DIR}/profile.lua"), files.dispatcher));
            staged.extend(files.modules);
        }
        if reviewed.needs_panacea() {
            let mods = files
                .profile_data
                .unwrap_or_else(|| self.root.join(PANACEA_MOD_DIR));
            let settings = if reviewed.requires_panacea_install() {
                new_panacea_configuration_for(&mods)?
            } else {
                panacea_configuration_for(&self.root, &mods)?
            };
            staged.push((PANACEA_SETTINGS.into(), settings));
            staged.extend(files.plugins);
        }
        let total = staged.len() as u64;
        for (index, (destination, bytes)) in staged.into_iter().enumerate() {
            check(observer, "staging-lua", index as u64, total)?;
            let digest = Digest::new(Sha256::digest(&bytes).into());
            self.stage(
                format!("lua-{index}.bin"),
                &destination,
                digest,
                reviewed,
                |file| Ok(file.write_all(&bytes)?),
            )?;
        }
        Ok(files.overlays)
    }

    fn stage_overlays(
        &mut self,
        overlays: Vec<PreparedOverlay>,
        reviewed: &LoaderState,
        observer: &mut Observer<'_>,
    ) -> Result<()> {
        let total = overlays.len() as u64;
        for (index, overlay) in overlays.into_iter().enumerate() {
            check(observer, "staging-panacea-overlays", index as u64, total)?;
            self.stage(
                format!("overlay-{index}.bin"),
                &overlay.destination,
                overlay.digest,
                reviewed,
                |file| {
                    copy_verified_file(&overlay.path, overlay.size, overlay.digest, file, observer)
                },
            )?;
        }
        Ok(())
    }

    fn stage(
        &mut self,
        name: String,
        destination: &str,
        new_digest: Digest,
        reviewed: &LoaderState,
        write: impl FnOnce(&mut File) -> Result<()>,
    ) -> Result<()> {
        let staged_path = relative(name);
        let mut file = File::create_new(self.build.staging_root.join(staged_path.as_path()))?;
        write(&mut file)?;
        file.sync_all()?;
        self.build.changes.push(StagedChange {
            destination: relative(destination),
            staged_path,
            new_digest,
            original_digest: reviewed
                .originals
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(destination))
                .and_then(|(_, digest)| *digest),
        });
        Ok(())
    }
}

impl BackendFiles {
    /// Whether these are the files that were reviewed.
    fn match_review(&self, reviewed: &LoaderState) -> bool {
        let installs_panacea = reviewed.requires_panacea_install();
        let installs_lua_only = !reviewed.reuses_existing_runtime() && !installs_panacea;
        let has_lua = !reviewed.needs_lua
            || !reviewed.reuses_existing_runtime()
            || reviewed.has_lua_backend();
        has_lua
            && reviewed.game == self.game
            && reviewed.needs_lua != self.dispatcher.is_empty()
            && reviewed
                .modules
                .iter()
                .eq(self.modules.iter().map(|(destination, _)| destination))
            && reviewed.plugins == self.plugin_destinations
            && reviewed.overlays == self.overlay_destinations
            && installs_lua_only == self.dll.is_some()
            && installs_panacea != self.panacea.is_empty()
    }
}
