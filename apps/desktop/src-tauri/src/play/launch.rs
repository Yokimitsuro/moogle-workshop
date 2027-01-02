//! The Play button: installs the profile and starts the game only if that worked.

use moogle_adapter_pc::lua_backend;
use moogle_adapter_ports::Choices;
use moogle_domain::{ProfileId, TransactionId};
use moogle_library::ModProfile;
use moogle_product_catalog::MELODY;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::Manager as _;
use tauri_plugin_opener::OpenerExt as _;

use super::apply::{BeforeWrite, Preparation, Request};
use super::clients::require_stopped_clients;
use super::jobs::{Job, Jobs, Running};
use super::restore::take_mods_out;
use super::saves::{self, OwnSaves, Session};
use super::start::Game;
use super::status::{ensure_launchable, status};
use super::{Explain, Result, can_install_mods};
use crate::library::storage::Storage;
use crate::library::store::{LibraryWrite, app_library_store};
use crate::system::host::current_host;

/// What happened when the person pressed Play.
#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Launch {
    /// The profile has its own saves, and the cloud of Steam has to be off first.
    SteamCloud,
    /// The game has started, or the profile needs something.
    #[serde(untagged)]
    Prepared(Preparation),
}

#[tauri::command]
pub async fn run_profile_launch(
    app: tauri::AppHandle,
    root: String,
    product_id: String,
    game_id: String,
    profile_id: Option<String>,
    operation_id: String,
    lua_consent_key: Option<String>,
) -> Result<Launch> {
    if app.state::<crate::khmelonmix::Jobs>().busy() {
        return Err("A KHMelonMix operation is already running.".into());
    }
    operation_id.parse::<TransactionId>().explain()?;
    let job = Arc::new(Job::new(operation_id, true));
    {
        let jobs = app.state::<Jobs>();
        let mut slot = jobs.0.lock().explain()?;
        if slot.is_some() {
            return Err("An installation is already running.".into());
        }
        *slot = Some(job.clone());
    }
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let root = Path::new(&root);
        let executable =
            moogle_installation_pc::validate_game_executable(&product_id, &game_id, root)?;
        ensure_launchable(root)?;
        // Before any change: a game that cannot be started is left as it is.
        let starter = Starter::find(&app, &game_id, root, executable.clone())?;
        let library_write = app.state::<LibraryWrite>();
        let _guard = library_write.lock().explain()?;
        let library = app_library_store(&app)?.load().explain()?;
        let profile = profile_id
            .map(|id| id.parse::<ProfileId>().explain())
            .transpose()?;
        let storage = Storage::read(&app)?;
        if profile.is_some() {
            storage.require_folder()?;
        }
        let stage = app.path().app_cache_dir().explain()?.join("pc-hd-staging");
        require_stopped_clients(root)?;
        let vault = saves::vault(&app)?;
        saves::repair(&vault)?;
        let mut profiles = library.profiles.iter();
        let own_saves = profiles
            .find(|one| Some(one.id) == profile)
            .and_then(|profile| OwnSaves::of(profile, &executable));
        if let Some(own_saves) = &own_saves
            && own_saves.needs_cloud_off(&vault)?
        {
            return Ok(Launch::SteamCloud);
        }
        let steam = moogle_store_steam::ensure_installation_idle(root)?;
        let mut before_write = || {
            require_stopped_clients(root)?;
            if moogle_store_steam::ensure_installation_idle(root)? != steam {
                return Err(
                    "Steam changed the installation metadata. Wait for game updates to finish."
                        .into(),
                );
            }
            Ok(())
        };
        let approved = crate::play::approved_code::store(&app)?;
        let request = Request {
            library: &library,
            profile,
            root,
            stage: &stage,
            prepared: &storage.prepared(),
            job: &job,
            prefer_direct_overlays: true,
            consent: lua_consent_key.as_deref(),
            approved: Some(&approved),
        };
        let prepared = prepare_for_play(&request, &game_id, &mut before_write)?;
        if let Preparation::LuaConsent { .. } = prepared {
            return Ok(Launch::Prepared(prepared));
        }
        before_write()?;
        ensure_launchable(root)?;
        hand_off(&job)?;
        let saves = own_saves
            .map(|own_saves| own_saves.start(vault, starter.documents()))
            .transpose()?;
        if let Err(error) = starter.start(&app, saves.as_ref()) {
            // No game is going to close, so the saves of the player come back now.
            if let Some(saves) = saves {
                saves.finish()?;
            }
            return Err(error);
        }
        Ok(Launch::Prepared(Preparation::Ready))
    })
    .await
    .explain()?
}

/// From here the game starts, and it is too late to cancel.
fn hand_off(job: &Job) -> Result<()> {
    // The atomic cancellation gate decides the final launch hand-off;
    // the progress lock only publishes the resulting UI state.
    let mut progress = job.progress.lock().explain()?;
    if !job.seal_cancellation() || !job.seal_launch() {
        return Err("Preparation cancelled; the game was not started.".into());
    }
    progress.cancellable = false;
    progress.phase = "launching".into();
    Ok(())
}

/// Who starts a game.
enum Starter {
    Program(Game),
    /// Its address in the store. Melody of Memory checks the account of the player with Epic.
    Store(String),
}

impl Starter {
    fn find(app: &tauri::AppHandle, id: &str, root: &Path, executable: PathBuf) -> Result<Self> {
        if id == MELODY {
            let limits = moogle_store_epic::DiscoveryLimits::default();
            let installed = moogle_store_epic::discover_epic_auto(current_host(), &[], &limits);
            if let Some(address) = moogle_store_epic::launch_address(&installed, root) {
                // On a Mac the launcher of Epic with this game is inside CrossOver.
                #[cfg(target_os = "macos")]
                if !address.starts_with("heroic:") {
                    return Game::in_launcher(app, root, executable, &address).map(Self::Program);
                }
                return Ok(Self::Store(address));
            }
        }
        Game::find(app, root, executable).map(Self::Program)
    }

    /// The folders where the game may keep its saves.
    fn documents(&self) -> &[PathBuf] {
        match self {
            Self::Program(game) => game.documents(),
            Self::Store(_) => &[],
        }
    }

    fn start(&self, app: &tauri::AppHandle, saves: Option<&Session>) -> Result<()> {
        match self {
            Self::Program(game) => game.start(saves),
            Self::Store(address) => app.opener().open_url(address, None::<&str>).explain(),
        }
    }
}

/// Leaves the game ready to start, with its profile or as it came.
pub(super) fn prepare_for_play(
    request: &Request<'_>,
    game: &str,
    before_write: &mut BeforeWrite<'_>,
) -> Result<Preparation> {
    if !request.job.report("checking", 0, 0) {
        return Err("Preparation cancelled.".into());
    }
    ensure_launchable(request.root)?;
    let profile = match request.profile {
        None => None,
        Some(id) => {
            let mut profiles = request.library.profiles.iter();
            let profile = profiles.find(|profile| profile.id == id);
            Some(profile.ok_or("Profile no longer exists")?)
        }
    };
    let is_other_game =
        |profile: &ModProfile| profile.game.as_ref().map(|id| id.as_str()) != Some(game);
    if profile.is_some_and(is_other_game) {
        return Err("The selected profile belongs to a different game.".into());
    }
    if !can_install_mods(game) {
        if profile.is_some_and(|profile| profile.mods.iter().any(|entry| entry.enabled)) {
            return Err("Installing mods for this game is not supported yet. The game was not started with a partial profile.".into());
        }
        // The mods of another game of the collection can stay.
        return Ok(Preparation::Ready);
    }
    crate::khmelonmix::migrate_legacy_collection_transactions(request.root)?;
    let installed = status(request.root)?.transactions;
    let mut files = installed.iter().flat_map(|transaction| &transaction.files);
    if !files.all(|path| is_known_file(path)) {
        return Err("The installation contains a snapshot outside the supported PC HD scope. Use recovery in Settings.".into());
    }
    let prepared = if profile.is_some() {
        std::fs::create_dir_all(request.stage).explain()?;
        request.apply(before_write)?
    } else {
        before_write()?;
        take_mods_out(request.root, &Choices::default(), request.job)?;
        Preparation::Ready
    };
    if matches!(prepared, Preparation::Ready) {
        // The game does not read them any more. If this fails, the next time tries again.
        for old in &request.prepared.old {
            let _ = lua_backend::forget_profile_caches(old, request.root);
        }
    }
    Ok(prepared)
}

/// A file that the profiles of this application can change.
fn is_known_file(path: &str) -> bool {
    if moogle_adapter_ports::is_managed_install_path(path) {
        return true;
    }
    let path = path.replace('\\', "/").to_ascii_lowercase();
    moogle_adapter_pc::is_package_path(&path)
        || moogle_adapter_pc::is_video_install_path(&path)
        || lua_backend::is_managed_install_path(&path)
        || moogle_adapter_unreal_pak::is_managed_install_path(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::storage::PreparedFolders;

    // Integration coverage uses only generated temporary installations.
    #[test]
    fn cancellation_prevents_even_a_vanilla_launch_preparation() {
        let job = Job::new("test".into(), true);
        assert!(job.request_cancellation());
        assert!(
            prepare_for_play(
                &Request {
                    library: &moogle_library::ModLibrary::default(),
                    profile: None,
                    root: Path::new("unused"),
                    stage: Path::new("unused"),
                    prepared: &PreparedFolders::default(),
                    job: &job,
                    prefer_direct_overlays: false,
                    consent: None,
                    approved: None,
                },
                moogle_adapter_pc::KH1_GAME,
                &mut || Ok(())
            )
            .is_err()
        );
    }

    #[test]
    fn the_interface_reads_every_answer_by_its_status() {
        let status = |answer: &Launch| serde_json::to_value(answer).unwrap()["status"].clone();
        assert_eq!(status(&Launch::SteamCloud), "steamCloud");
        assert_eq!(status(&Launch::Prepared(Preparation::Ready)), "ready");
    }

    #[test]
    fn a_cancelled_game_is_not_opened() {
        let job = Job::new("test".into(), true);
        assert!(job.request_stop());
        assert!(hand_off(&job).unwrap_err().contains("cancelled"));

        let job = Job::new("test".into(), true);
        hand_off(&job).unwrap();
        assert!(!job.request_stop());
        assert_eq!(job.progress.lock().unwrap().phase, "launching");
    }

    #[test]
    fn every_installed_game_can_have_mods() {
        for game in moogle_product_catalog::KH_GAMES {
            assert!(can_install_mods(game.id), "{}", game.id);
        }
        assert!(!can_install_mods("kh-missing-link"));
    }

    #[test]
    fn late_cancellation_suppresses_launch_after_write_cancellation_is_sealed() {
        let job = Job::new("test".into(), true);
        assert!(job.seal_cancellation());
        assert!(job.request_stop());
        assert!(!job.seal_launch());
    }

    #[test]
    fn snapshot_scope_accepts_only_canonical_pairs_and_owned_runtime_files() {
        for path in [
            "Image/dt/kh1_first.hed",
            "Image/dt/Recom.pkg",
            "image/dt/kh2_sixth.pkg",
            "IMAGE\\DT\\BBS_FOURTH.HED",
            "image/dt/kh3d_first.pkg",
            "Image/dt/Theater.hed",
            "Image/dt/theater.pkg",
            "Image/en/bbs_first.pkg",
            "Image/jp/kh2_first.hed",
            lua_backend::LUA_RUNTIME,
            lua_backend::PANACEA_RUNTIME,
            "LuaBackend.toml",
            ".moogle-lua-kh1/profile.lua",
            "panacea_settings.txt",
            "LuaBackend.dll",
            "dependencies/bass.dll",
            ".moogle-panacea/kh1/remastered/aw03.ard/SP_aw03_ard3f5.binl",
            ".moogle-panacea/kh2/dll/example.dll",
            "KINGDOM HEARTS 0.2 Birth by Sleep/Content/Paks/~mods/Moogle_000000_test_abcd_P.pak",
            "KINGDOM HEARTS III/Content/Paks/~mods/Moogle_000001_test_abcd_P.pak",
            "mods/Cloud (Moogle 00C1)",
            ".moogle-workshop-mods/Cloud (Moogle 00C1)",
            "hd\\room\\Sora.png",
        ] {
            assert!(is_known_file(path), "rejected {path}");
        }
        for path in [
            "Image/dt/bbs_fifth.pkg",
            "Image/dt/bbs_first.bin",
            "Image/bbs_first.pkg",
            "other/DBGHELP.dll",
            ".moogle-lua-kh1/unmanaged.lua",
            ".moogle-panacea/unknown/file.bin",
            ".moogle-panacea/kh1/../outside.bin",
            ".moogle-panacea/kh1/C:/outside.bin",
            ".moogle-panacea/kh1/",
            "KINGDOM HEARTS III/Content/Paks/~mods/user_P.pak",
            "mods/Cloud",
            "sd/OFFLINE0.TXT",
        ] {
            assert!(!is_known_file(path), "accepted {path}");
        }
    }
}
