use moogle_transaction::{InstallControl, InstallEvent, TransactionState};
use std::sync::Arc;

use super::clients::{require_closed_games, require_closed_others, require_closed_port};
use super::jobs::Job;
use super::status::status;

#[test]
fn process_gate_is_conservative_and_fails_closed() {
    // The idle privileged helper is not the client that requests game updates.
    let check = |names: &[&str], steam_owned| {
        let names = names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>();
        require_closed_games(&names, steam_owned)
    };
    assert!(check(&["SteamService.exe"], false).is_ok());
    assert!(check(&["steam.exe", "steamwebhelper.exe", "explorer.exe"], false).is_ok());
    assert!(check(&[], false).is_err() && check(&[], true).is_err());
    for name in [
        "KINGDOM HEARTS FINAL MIX.exe",
        "EpicGamesLauncher.exe",
        "MelonMix.exe",
    ] {
        let names = ["explorer.exe", name];
        assert!(check(&names, false).is_err(), "{name}");
        // Steam ownership only excuses the Epic launcher, never a running game.
        assert_eq!(check(&names, true).is_ok(), name.contains("Epic"), "{name}");
    }
}

#[test]
fn only_its_own_program_blocks_a_game_with_loose_files() {
    let check = |names: &[&str], game| {
        let names = names.iter().map(|name| (*name).to_owned());
        require_closed_port(&names.collect::<Vec<_>>(), game)
    };
    let others = [
        "explorer.exe",
        "KINGDOM HEARTS III.exe",
        "EpicGamesLauncher.exe",
        "khdays-studio.exe",
    ];
    for (game, program) in [
        ("kh-358-2-days-port", "KHDAYS-native.exe"),
        ("kh-coded", "kh coded.exe"),
        ("kh-melody-of-memory", "KINGDOM HEARTS Melody of Memory.exe"),
    ] {
        assert!(check(&others, game).is_ok());
        assert!(check(&["explorer.exe", program], game).is_err());
        assert!(check(&[], game).is_err());
    }
}

#[test]
fn status_never_initializes_or_mutates_an_installation() {
    let dir = tempfile::tempdir().unwrap();
    assert!(status(dir.path()).unwrap().transactions.is_empty());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn cancellation_is_cooperative_and_restore_is_not_cancellable() {
    let job = Job::new("test".into(), true);
    assert!(job.report("staging", 1, 2));
    assert!(job.request_cancellation());
    assert!(!job.report("staging", 2, 2));
    job.event(InstallEvent::State(TransactionState::RollingBack));
    assert!(!job.progress.lock().unwrap().cancellable);
}

#[test]
fn commit_boundary_seals_writes_or_honours_an_accepted_cancellation() {
    let cancelled = Job::new("cancelled".into(), true);
    assert!(cancelled.request_cancellation());
    assert_eq!(
        cancelled.event(InstallEvent::State(TransactionState::Committing)),
        InstallControl::Cancel
    );

    let committed = Job::new("committed".into(), true);
    assert_eq!(
        committed.event(InstallEvent::State(TransactionState::Committing)),
        InstallControl::Continue
    );
    assert!(!committed.request_cancellation());
    assert!(!committed.progress.lock().unwrap().cancellable);
}

#[test]
fn cancellation_request_does_not_wait_for_the_progress_mutex() {
    let job = Arc::new(Job::new("test".into(), true));
    let progress = job.progress.lock().unwrap();
    let request = {
        let job = job.clone();
        std::thread::spawn(move || job.request_cancellation())
    };
    assert!(request.join().unwrap());
    drop(progress);
    assert!(job.cancellation_requested());
    assert!(!job.report("checking", 1, 2));
}

#[test]
fn transaction_progress_counts_forward_while_restore_events_run_in_reverse() {
    let job = Job::new("test".into(), true);
    job.begin_work(3, 300);
    job.event(InstallEvent::BeforeRestore(2));
    assert_eq!(job.progress.lock().unwrap().entry, 1);
    job.event(InstallEvent::Bytes {
        phase: "restoring",
        entry: 2,
        completed: 50,
        total: 100,
    });
    job.event(InstallEvent::AfterRestore(0));
    job.event(InstallEvent::State(TransactionState::RolledBack));
    let progress = job.progress.lock().unwrap();
    assert_eq!(progress.entry, 3);
    assert_eq!((progress.completed, progress.total), (300, 300));
}

#[test]
fn restore_boundary_serializes_accepted_cancellation_before_any_write() {
    let job = Job::new("test".into(), true);
    job.begin_work(1, 100);
    assert!(job.request_cancellation());

    assert_eq!(
        job.event(InstallEvent::Bytes {
            phase: "restore-ready",
            entry: 0,
            completed: 0,
            total: 0,
        }),
        InstallControl::Cancel
    );
    assert!(job.progress.lock().unwrap().cancellable);
}

#[test]
fn restore_boundary_disables_cancellation_before_any_write() {
    let job = Job::new("test".into(), true);
    job.begin_work(1, 100);

    assert_eq!(
        job.event(InstallEvent::Bytes {
            phase: "restore-ready",
            entry: 0,
            completed: 0,
            total: 0,
        }),
        InstallControl::Continue
    );
    let progress = job.progress.lock().unwrap();
    assert_eq!(progress.phase, "restore-ready");
    assert!(!progress.cancellable);
}

#[test]
fn transaction_progress_accumulates_bytes_across_files() {
    let job = Job::new("test".into(), true);
    job.begin_work(2, 300);
    for completed in [0, 50, 100] {
        job.event(InstallEvent::Bytes {
            phase: "staging",
            entry: 0,
            completed,
            total: 100,
        });
    }
    for completed in [0, 100] {
        job.event(InstallEvent::Bytes {
            phase: "staging",
            entry: 1,
            completed,
            total: 200,
        });
    }
    let progress = job.progress.lock().unwrap();
    assert_eq!((progress.completed, progress.total), (200, 300));
    assert_eq!((progress.entry, progress.entries), (2, 2));
}

#[test]
fn transaction_progress_includes_adapter_validation_in_the_global_total() {
    let job = Job::new("test".into(), true);
    job.begin_work(1, 300);
    for completed in [0, 50, 100] {
        assert!(job.report_work("validating", completed, 100));
    }
    for completed in [0, 100, 200] {
        job.event(InstallEvent::Bytes {
            phase: "staging",
            entry: 0,
            completed,
            total: 200,
        });
    }
    let progress = job.progress.lock().unwrap();
    assert_eq!((progress.completed, progress.total), (300, 300));
    assert_eq!((progress.entry, progress.entries), (1, 1));
}

#[test]
fn preparation_progress_never_resets_for_a_new_stream_or_phase() {
    let job = Job::new("test".into(), true);
    for completed in [0, 50, 100] {
        assert!(job.report_work("verifying", completed, 100));
    }
    for completed in [0, 25] {
        assert!(job.report_work("verifying", completed, 25));
    }
    assert!(job.report_work("building", 10, 200));
    let progress = job.progress.lock().unwrap();
    assert_eq!(progress.completed, 135);
    assert_eq!(progress.total, 0);
    assert_eq!(progress.phase, "building");
}

#[test]
fn a_save_does_not_change_while_an_emulator_is_open() {
    let check = |program: &str| require_closed_others(&["explorer.exe".into(), program.into()]);
    for program in [
        "pcsx2-qt.exe",
        "RPCS3.exe",
        "PPSSPPWindows64.exe",
        "pcsx2-v2.2.0-li",
        "khdays-native.exe",
        "Recoded PC.exe",
    ] {
        assert!(check(program).unwrap_err().contains(program));
    }
    assert!(check("steam.exe").is_ok());
}
