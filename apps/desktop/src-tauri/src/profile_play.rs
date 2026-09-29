//! Play prepares the selected snapshot and launches only after successful completion.
use super::*;

#[tauri::command]
pub async fn run_profile_launch(
    app: tauri::AppHandle,
    root: String,
    product_id: String,
    game_id: String,
    profile_id: Option<String>,
    operation_id: String,
    lua_consent_key: Option<String>,
) -> Result<Preparation> {
    if app.state::<super::super::khmelonmix::Jobs>().busy() {
        return Err("A KHMelonMix operation is already running.".into());
    }
    operation_id
        .parse::<TransactionId>()
        .map_err(|e| e.to_string())?;
    let job = Arc::new(Job {
        cancel: AtomicBool::new(false),
        progress: Mutex::new(Progress {
            operation_id,
            phase: "checking".into(),
            completed: 0,
            total: 0,
            entry: 0,
            entries: 0,
            cancellable: true,
        }),
        stream_completed: Mutex::new((String::new(), 0)),
    });
    {
        let jobs = app.state::<Jobs>();
        let mut slot = jobs.0.lock().map_err(|e| e.to_string())?;
        if slot.is_some() {
            return Err("An installation is already running.".into());
        }
        *slot = Some(job.clone());
    }
    let running = Running(app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _running = running;
        let root = Path::new(&root);
        let executable = crate::validate_game_executable(&product_id, &game_id, root)?;
        ensure_launchable(root)?;
        let library_write = app.state::<LibraryWrite>();
        let _guard = library_write.lock().map_err(|e| e.to_string())?;
        let library = app_library_store(&app)?.load().map_err(|e| e.to_string())?;
        let profile = profile_id
            .map(|id| id.parse::<ProfileId>().map_err(|e| e.to_string()))
            .transpose()?;
        let stage = app
            .path()
            .app_cache_dir()
            .map_err(|e| e.to_string())?
            .join("pc-hd-staging");
        require_stopped_clients()?;
        let steam = moogle_store_steam::ensure_installation_idle(root)?;
        let mut before_write = || {
            require_stopped_clients()?;
            if moogle_store_steam::ensure_installation_idle(root)? != steam {
                return Err(
                    "Steam changed the installation metadata. Wait for game updates to finish."
                        .into(),
                );
            }
            Ok(())
        };
        let prepared = prepare_for_play_with_runtime(
            &library,
            profile,
            &game_id,
            root,
            &stage,
            &job,
            &mut before_write,
            true,
            lua_consent_key.as_deref(),
        )?;
        if let Preparation::LuaConsent { .. } = prepared {
            return Ok(prepared);
        }
        before_write()?;
        ensure_launchable(root)?;
        {
            // Cancellation and the final launch hand-off share this lock.
            let mut progress = job.progress.lock().map_err(|e| e.to_string())?;
            if job.cancel.load(Ordering::Acquire) {
                return Err("Preparation cancelled; the game was not started.".into());
            }
            progress.cancellable = false;
            progress.phase = "launching".into();
        }
        crate::start_game_process(&executable)?;
        Ok(Preparation::Ready)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
pub(super) fn prepare_for_play(
    library: &moogle_library::ModLibrary,
    profile: Option<ProfileId>,
    game: &str,
    root: &Path,
    stage: &Path,
    job: &Job,
    before_write: &mut dyn FnMut() -> Result<()>,
) -> Result<()> {
    match prepare_for_play_with_runtime(
        library,
        profile,
        game,
        root,
        stage,
        job,
        before_write,
        false,
        None,
    )? {
        Preparation::Ready => Ok(()),
        _ => Err("Lua runtime consent required".into()),
    }
}

#[allow(clippy::too_many_arguments)]
fn prepare_for_play_with_runtime(
    library: &moogle_library::ModLibrary,
    profile: Option<ProfileId>,
    game: &str,
    root: &Path,
    stage: &Path,
    job: &Job,
    before_write: &mut dyn FnMut() -> Result<()>,
    prefer_direct_overlays: bool,
    lua_consent_key: Option<&str>,
) -> Result<Preparation> {
    if !job.report("checking", 0, 0) {
        return Err("Preparation cancelled.".into());
    }
    ensure_launchable(root)?;
    let selected = profile
        .map(|id| {
            library
                .profiles
                .iter()
                .find(|p| p.id == id)
                .ok_or_else(|| "Profile no longer exists".to_owned())
        })
        .transpose()?;
    if selected.is_some_and(|p| p.game.as_ref().map(|g| g.as_str()) != Some(game)) {
        return Err("The selected profile belongs to a different game.".into());
    }
    if !matches!(
        game,
        GAME | RECOM_GAME | KH2_GAME | BBS_GAME | DDD_GAME | BBS_02_GAME | KH3_GAME
    ) {
        if selected.is_some_and(|p| p.mods.iter().any(|m| m.enabled)) {
            return Err("Installing mods for this game is not supported yet. The game was not started with a partial profile.".into());
        }
        // Unsupported games must not remove a managed snapshot in the shared collection.
        return Ok(Preparation::Ready);
    }
    crate::khmelonmix::migrate_legacy_collection_transactions(root)?;
    let state = status(root)?;
    if state
        .transactions
        .iter()
        .flat_map(|t| &t.files)
        .any(|path| !supported_snapshot_path(path))
    {
        return Err("The installation contains a snapshot outside the supported PC HD scope. Use recovery in Settings.".into());
    }
    if let Some(profile) = profile {
        std::fs::create_dir_all(stage).map_err(|e| e.to_string())?;
        apply_with_runtime(
            library,
            profile,
            root,
            "dt",
            stage,
            job,
            before_write,
            prefer_direct_overlays,
            lua_consent_key,
        )
    } else {
        before_write()?;
        restore_originals_for_job(root, job)?;
        Ok(Preparation::Ready)
    }
}

fn supported_snapshot_path(path: &str) -> bool {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    if lua_backend::is_managed_install_path(&path) {
        return true;
    }
    if moogle_adapter_unreal_pak::is_managed_install_path(&path) {
        return true;
    }
    let Some((stem, extension)) = path
        .strip_prefix("image/dt/")
        .and_then(|path| path.rsplit_once('.'))
    else {
        return false;
    };
    matches!(extension, "hed" | "pkg")
        && matches!(
            stem,
            "kh1_first"
                | "kh1_second"
                | "kh1_third"
                | "kh1_fourth"
                | "kh1_fifth"
                | "recom"
                | "kh2_first"
                | "kh2_second"
                | "kh2_third"
                | "kh2_fourth"
                | "kh2_fifth"
                | "kh2_sixth"
                | "bbs_first"
                | "bbs_second"
                | "bbs_third"
                | "bbs_fourth"
                | "kh3d_first"
                | "kh3d_second"
                | "kh3d_third"
                | "kh3d_fourth"
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    // Integration coverage uses only generated temporary installations.
    #[test]
    fn cancellation_prevents_even_a_vanilla_launch_preparation() {
        let job = Job {
            cancel: AtomicBool::new(true),
            progress: Mutex::new(Progress {
                operation_id: "test".into(),
                phase: "checking".into(),
                completed: 0,
                total: 0,
                entry: 0,
                entries: 0,
                cancellable: true,
            }),
            stream_completed: Mutex::new((String::new(), 0)),
        };
        assert!(
            prepare_for_play(
                &moogle_library::ModLibrary::default(),
                None,
                GAME,
                Path::new("unused"),
                Path::new("unused"),
                &job,
                &mut || Ok(())
            )
            .is_err()
        );
    }

    #[test]
    fn snapshot_scope_accepts_only_canonical_pairs_and_owned_runtime_files() {
        for path in [
            "Image/dt/kh1_first.hed",
            "Image/dt/Recom.pkg",
            "image/dt/kh2_sixth.pkg",
            "IMAGE\\DT\\BBS_FOURTH.HED",
            "image/dt/kh3d_first.pkg",
            "DBGHELP.dll",
            "LuaBackend.toml",
            ".moogle-lua-kh1/profile.lua",
            "panacea_settings.txt",
            "LuaBackend.dll",
            "dependencies/bass.dll",
            ".moogle-panacea/kh1/remastered/aw03.ard/SP_aw03_ard3f5.binl",
            ".moogle-panacea/kh2/dll/example.dll",
            "KINGDOM HEARTS 0.2 Birth by Sleep/Content/Paks/~mods/Moogle_000000_test_abcd_P.pak",
            "KINGDOM HEARTS III/Content/Paks/~mods/Moogle_000001_test_abcd_P.pak",
        ] {
            assert!(supported_snapshot_path(path), "rejected {path}");
        }
        for path in [
            "Image/dt/bbs_fifth.pkg",
            "Image/dt/bbs_first.bin",
            "Image/en/bbs_first.pkg",
            "other/DBGHELP.dll",
            ".moogle-lua-kh1/unmanaged.lua",
            ".moogle-panacea/unknown/file.bin",
            ".moogle-panacea/kh1/../outside.bin",
            ".moogle-panacea/kh1/C:/outside.bin",
            ".moogle-panacea/kh1/",
            "KINGDOM HEARTS III/Content/Paks/~mods/user_P.pak",
        ] {
            assert!(!supported_snapshot_path(path), "accepted {path}");
        }
    }
}
