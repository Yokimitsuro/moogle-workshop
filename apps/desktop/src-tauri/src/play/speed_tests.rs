//! Manual timing of Play on a disposable copy of a real installation.
//!
//! - `MOOGLE_SPEED_ROOT`: the copy; its steamapps folder must be inside `moogle-e2e`.
//! - `MOOGLE_SPEED_MODS`: a folder with `.khmod` files.
//! - `MOOGLE_SPEED_WORK`: a folder for caches.
//! - `MOOGLE_SPEED_STEPS`: profiles to play in order, such as
//!   `kh2-final-mix:a8f3|kh2-final-mix:a8f3,f0af|-`. Each mod is the start of its
//!   file name; `-` restores the original files.

use moogle_adapter_pc::{KH2_GAME, edition_for_game};
use moogle_domain::{EditionId, GameId};
use moogle_library::ModLibrary;
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_profile_planner::package_record;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::apply::{Preparation, Request};
use super::jobs::Job;
use super::launch::prepare_for_play;
use crate::library::storage::PreparedFolders;

fn setting(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

/// Samples the visible phase, so the measured code needs no extra hooks.
fn timed<T>(job: &Job, work: impl FnOnce() -> T) -> (T, Duration, Vec<(String, u128)>) {
    let finished = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        let sampler = scope.spawn(|| {
            let mut phases: Vec<(String, u128)> = Vec::new();
            let mut last = Instant::now();
            while !finished.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(1));
                let phase = job.progress.lock().unwrap().phase.clone();
                let elapsed = last.elapsed().as_micros();
                last = Instant::now();
                match phases.iter_mut().find(|(name, _)| *name == phase) {
                    Some((_, total)) => *total += elapsed,
                    None => phases.push((phase, elapsed)),
                }
            }
            phases
        });
        let start = Instant::now();
        let result = work();
        let elapsed = start.elapsed();
        finished.store(true, Ordering::Release);
        (result, elapsed, sampler.join().unwrap())
    })
}

#[test]
#[ignore = "needs a disposable copy of a real installation"]
fn play_timings() {
    let root = PathBuf::from(setting("MOOGLE_SPEED_ROOT"));
    assert!(
        root.components()
            .any(|part| part.as_os_str() == "moogle-e2e"),
        "refusing to write to an installation outside a moogle-e2e folder"
    );
    let work = PathBuf::from(setting("MOOGLE_SPEED_WORK"));
    let stage = work.join("pc-hd-staging");
    let prepared = PreparedFolders {
        current: work.join("pc-hd-profile-cache"),
        old: Vec::new(),
    };
    std::fs::create_dir_all(&stage).unwrap();
    let mut library = ModLibrary::default();
    let mut packages = BTreeMap::new();
    for entry in std::fs::read_dir(setting("MOOGLE_SPEED_MODS")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let package = ModPackage::open(&path, &PackageLimits::default()).unwrap();
        let record = package_record(&package);
        let choice = (record.key.clone(), record.variants[0].id.clone());
        // Two packages of the same mod cannot share a library; keep the first.
        if library.import_package(record).is_ok() {
            packages.insert(name, choice);
        }
    }
    let mut profiles = BTreeMap::new();
    for step in setting("MOOGLE_SPEED_STEPS").split('|') {
        let (game, mods) = step.split_once(':').unwrap_or((KH2_GAME, ""));
        let profile = (step != "-").then(|| {
            *profiles.entry(step.to_owned()).or_insert_with(|| {
                let profile = library
                    .create_game_profile(
                        step,
                        EditionId::new(edition_for_game(game).unwrap()).unwrap(),
                        GameId::new(game).unwrap(),
                    )
                    .unwrap();
                for (priority, prefix) in mods.split(',').enumerate() {
                    let (key, variant) = packages
                        .iter()
                        .find(|(name, _)| name.starts_with(prefix))
                        .map(|(_, choice)| choice.clone())
                        .unwrap_or_else(|| panic!("no package starts with {prefix}"));
                    library
                        .assign_mod(profile, key.clone(), &variant, priority as i32)
                        .unwrap();
                    library.set_mod_enabled(profile, &key.mod_id, true).unwrap();
                }
                profile
            })
        });
        let mut consent = None;
        loop {
            let job = Job::new("speed".into(), true);
            let (result, elapsed, mut phases) = timed(&job, || {
                let request = Request {
                    library: &library,
                    profile,
                    root: &root,
                    language: "dt",
                    stage: &stage,
                    prepared: &prepared,
                    job: &job,
                    prefer_direct_overlays: true,
                    consent: consent.as_deref(),
                    approved: None,
                };
                prepare_for_play(&request, game, &mut || Ok(()))
            });
            phases.sort_by_key(|(_, micros)| std::cmp::Reverse(*micros));
            let detail = phases
                .iter()
                .filter(|(_, micros)| *micros >= 20_000)
                .map(|(name, micros)| format!("{name} {} ms", micros / 1000))
                .collect::<Vec<_>>()
                .join(", ");
            let outcome = match &result {
                Ok(Preparation::Ready) => "ready".to_owned(),
                Ok(Preparation::LuaConsent { .. }) => "asks for consent".to_owned(),
                Err(error) => format!("ERROR {error}"),
            };
            println!(
                "{:>8} ms  {step}  {outcome}  [{detail}]",
                elapsed.as_millis()
            );
            match result {
                Ok(Preparation::LuaConsent { key, .. }) if consent.is_none() => consent = Some(key),
                _ => break,
            }
        }
    }
}
