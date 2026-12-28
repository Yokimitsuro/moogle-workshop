//! Adds the runtime files to a prepared build.

use moogle_adapter_api::Observer;
use moogle_domain::Digest;
use moogle_transaction::StagedChange;
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::Write;

use super::backend_files::BackendFiles;
use super::configuration::{new_panacea_configuration_for, panacea_configuration_for};
use super::files::{PANACEA_MOD_DIR, PANACEA_SETTINGS, copy_verified_file};
use super::inspect::inspect_requirements;
use super::loader::LoaderState;
use crate::error::{Error, Result};
use crate::games::{BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME};
use crate::prepared::{PreparedBuild, relative};
use crate::progress::check;

impl PreparedBuild {
    /// Adds the approved runtime content to the SAME transaction as asset
    /// containers. Called only after restoring previously owned files.
    pub fn with_lua_backend(
        self,
        files: BackendFiles,
        reviewed: &LoaderState,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        self.with_lua_backend_and_overlays(files, reviewed, observer)
    }

    /// Files already in the cache stay there. They do nothing until the settings that
    /// point to them are installed.
    pub fn with_lua_backend_and_overlays(
        mut self,
        files: BackendFiles,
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
        if inspect_requirements(
            &self.root,
            &[],
            reviewed.game,
            reviewed.needs_lua,
            &reviewed.plugins,
            &reviewed.overlays,
            observer,
        )? != reviewed.after_owned_restore()
        {
            return Err(Error::Changed);
        }
        self.lua_review = Some(reviewed.clone());
        if reviewed.game != files.game
            || reviewed.needs_lua != !files.dispatcher.is_empty()
            || reviewed.plugins != files.plugin_destinations
            || reviewed.overlays != files.overlay_destinations
            || (reviewed.needs_lua
                && reviewed.reuses_existing_runtime()
                && !reviewed.has_lua_backend())
        {
            return Err(Error::Changed);
        }
        let installs_panacea = reviewed.requires_panacea_install();
        let installs_standalone = !reviewed.reuses_existing_runtime() && !installs_panacea;
        if files.dll.is_some() != installs_standalone
            || installs_panacea != !files.panacea.is_empty()
        {
            return Err(Error::Changed);
        }
        let installation_mod_root = self.root.join(PANACEA_MOD_DIR);
        let mod_root = files
            .profile_data
            .as_deref()
            .unwrap_or(&installation_mod_root);
        let mut staged: Vec<(String, Vec<u8>)> = Vec::new();
        if let Some(dll) = files.dll {
            staged.push(("DBGHELP.dll".into(), dll));
        }
        staged.extend(files.panacea);
        if reviewed.needs_lua {
            staged.push(("LuaBackend.toml".into(), files.config));
            staged.push((".moogle-lua-kh1/profile.lua".into(), files.dispatcher));
        }
        if reviewed.needs_panacea() {
            staged.push((
                PANACEA_SETTINGS.into(),
                if installs_panacea {
                    new_panacea_configuration_for(mod_root)?
                } else {
                    panacea_configuration_for(&self.root, mod_root)?
                },
            ));
            staged.extend(files.plugins);
        }
        let total = staged.len() as u64;
        for (index, (destination, bytes)) in staged.into_iter().enumerate() {
            check(observer, "staging-lua", index as u64, total)?;
            let staged_path = relative(format!("lua-{index}.bin"));
            let mut file = File::create_new(self.build.staging_root.join(staged_path.as_path()))?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            self.build.changes.push(StagedChange {
                destination: relative(&destination),
                staged_path,
                new_digest: Digest::new(Sha256::digest(bytes).into()),
                original_digest: reviewed
                    .originals
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(&destination))
                    .and_then(|(_, digest)| *digest),
            });
        }
        let overlay_total = files.overlays.len() as u64;
        for (index, overlay) in files.overlays.into_iter().enumerate() {
            check(
                observer,
                "staging-panacea-overlays",
                index as u64,
                overlay_total,
            )?;
            let staged_path = relative(format!("overlay-{index}.bin"));
            let mut file = File::create_new(self.build.staging_root.join(staged_path.as_path()))?;
            copy_verified_file(
                &overlay.path,
                overlay.size,
                overlay.digest,
                &mut file,
                observer,
            )?;
            file.sync_all()?;
            self.build.changes.push(StagedChange {
                destination: relative(&overlay.destination),
                staged_path,
                new_digest: overlay.digest,
                original_digest: reviewed
                    .originals
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(&overlay.destination))
                    .and_then(|(_, digest)| *digest),
            });
        }
        self.validate(&self.build, observer)?;
        Ok(self)
    }
}
