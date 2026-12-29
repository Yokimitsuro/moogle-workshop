use moogle_adapter_pc::BuildEvent;
use moogle_transaction::{InstallControl, InstallEvent, TransactionState};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use tauri::Manager;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    operation_id: String,
    pub(super) phase: String,
    pub(super) completed: u64,
    pub(super) total: u64,
    pub(super) entry: u64,
    pub(super) entries: u64,
    pub(super) cancellable: bool,
}

pub(super) struct Job {
    pub(super) operation_id: String,
    /// Controls cooperative work cancellation before the first game write.
    cancellation: AtomicU8,
    /// Stops the game from starting after a cancellation, even while files are being restored.
    launch_cancellation: AtomicU8,
    pub(super) progress: Mutex<Progress>,
    /// The bytes of each file in the current step. Several files can go at the same time.
    streams: Mutex<(String, HashMap<usize, u64>)>,
}

const CANCELLATION_OPEN: u8 = 0;
const CANCELLATION_REQUESTED: u8 = 1;
const CANCELLATION_SEALED: u8 = 2;

#[derive(Default)]
pub struct Jobs(pub(super) Mutex<Option<Arc<Job>>>);

impl Jobs {
    pub fn busy(&self) -> bool {
        self.0.lock().map_or(true, |v| v.is_some())
    }
}

impl Job {
    pub(super) fn new(operation_id: String, cancellable: bool) -> Self {
        Self {
            operation_id: operation_id.clone(),
            cancellation: AtomicU8::new(if cancellable {
                CANCELLATION_OPEN
            } else {
                CANCELLATION_SEALED
            }),
            launch_cancellation: AtomicU8::new(CANCELLATION_OPEN),
            progress: Mutex::new(Progress {
                operation_id,
                phase: "checking".into(),
                completed: 0,
                total: 0,
                entry: 0,
                entries: 0,
                cancellable,
            }),
            streams: Mutex::default(),
        }
    }

    pub(super) fn cancellation_requested(&self) -> bool {
        self.cancellation.load(Ordering::Acquire) == CANCELLATION_REQUESTED
    }

    /// Accepts a cancellation while nothing has been written.
    /// It does not wait for the progress lock, so the button always answers.
    pub(super) fn request_cancellation(&self) -> bool {
        match self.cancellation.compare_exchange(
            CANCELLATION_OPEN,
            CANCELLATION_REQUESTED,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) | Err(CANCELLATION_REQUESTED) => true,
            Err(_) => false,
        }
    }

    fn request_launch_cancellation(&self) -> bool {
        match self.launch_cancellation.compare_exchange(
            CANCELLATION_OPEN,
            CANCELLATION_REQUESTED,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) | Err(CANCELLATION_REQUESTED) => true,
            Err(_) => false,
        }
    }

    /// Asks to stop early and not to start the game.
    /// A restoration that has begun still finishes.
    pub(super) fn request_stop(&self) -> bool {
        let launch = self.request_launch_cancellation();
        let work = self.request_cancellation();
        launch || work
    }

    /// Closes the last read-only cancellation boundary. A request that won the
    /// race is observed before any destination can be restored or launched.
    pub(super) fn seal_cancellation(&self) -> bool {
        match self.cancellation.compare_exchange(
            CANCELLATION_OPEN,
            CANCELLATION_SEALED,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) | Err(CANCELLATION_SEALED) => true,
            Err(CANCELLATION_REQUESTED) => false,
            Err(_) => false,
        }
    }

    pub(super) fn seal_launch(&self) -> bool {
        match self.launch_cancellation.compare_exchange(
            CANCELLATION_OPEN,
            CANCELLATION_SEALED,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) | Err(CANCELLATION_SEALED) => true,
            Err(CANCELLATION_REQUESTED) => false,
            Err(_) => false,
        }
    }

    fn force_seal_cancellation(&self) {
        self.cancellation
            .store(CANCELLATION_SEALED, Ordering::Release);
    }

    pub(super) fn reopen_cancellation(&self) {
        self.cancellation
            .store(CANCELLATION_OPEN, Ordering::Release);
        self.set_cancellable(true);
    }

    pub(super) fn set_cancellable(&self, cancellable: bool) {
        if cancellable {
            let _ = self.cancellation.compare_exchange(
                CANCELLATION_SEALED,
                CANCELLATION_OPEN,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
        } else if !self.cancellation_requested() {
            self.force_seal_cancellation();
        }
        if let Ok(mut progress) = self.progress.lock() {
            progress.cancellable = cancellable;
        }
    }

    pub(super) fn begin_work(&self, entries: usize, total: u64) {
        self.forget_streams();
        if let Ok(mut progress) = self.progress.lock() {
            progress.entry = 0;
            progress.entries = entries as u64;
            progress.completed = 0;
            progress.total = total;
        }
    }

    pub(super) fn end_work(&self) {
        self.forget_streams();
        if let Ok(mut progress) = self.progress.lock() {
            progress.entry = 0;
            progress.entries = 0;
        }
    }

    pub(super) fn report(&self, phase: &str, completed: u64, total: u64) -> bool {
        self.forget_streams();
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            progress.completed = completed;
            progress.total = total;
            if phase == "restoring" {
                progress.cancellable = false;
            }
        }
        !self.cancellation_requested()
    }

    /// The bytes of a file since the last time. A file that is read again starts from zero.
    fn stream_delta(&self, phase: &str, entry: usize, completed: u64) -> u64 {
        let Ok(mut streams) = self.streams.lock() else {
            return 0;
        };
        if streams.0 != phase {
            *streams = (phase.into(), HashMap::new());
        }
        let previous = streams.1.insert(entry, completed).unwrap_or(0);
        completed.checked_sub(previous).unwrap_or(completed)
    }

    fn forget_streams(&self) {
        if let Ok(mut streams) = self.streams.lock() {
            *streams = Default::default();
        }
    }

    pub(super) fn report_work(&self, phase: &str, completed: u64, _total: u64) -> bool {
        let delta = self.stream_delta(phase, 0, completed);
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            if progress.total > 0 {
                progress.completed = progress.completed.saturating_add(delta).min(progress.total);
            } else {
                // One counter for all files, so the percentage never goes back.
                progress.completed = progress.completed.saturating_add(delta);
                progress.total = 0;
            }
        }
        !self.cancellation_requested()
    }

    /// Progress of the adapters of the games.
    pub(super) fn build_event(&self, event: BuildEvent) -> bool {
        self.report_work(event.phase, event.completed, event.total)
    }

    /// The same for the adapters that count files. Here the whole number is known.
    pub(super) fn files_event(&self, event: BuildEvent) -> bool {
        self.report(event.phase, event.completed, event.total)
    }

    fn report_bytes(&self, phase: &str, entry: usize, completed: u64, total: u64) -> bool {
        let delta = self.stream_delta(phase, entry, completed);
        if let Ok(mut progress) = self.progress.lock() {
            // Last point before restoring. Either the cancellation or the restoration wins here.
            if phase == "restore-ready" {
                if !self.seal_cancellation() {
                    return false;
                }
                progress.cancellable = false;
            }
            progress.phase = phase.into();
            if progress.entries > 0 && progress.total > 0 {
                progress.completed = progress.completed.saturating_add(delta).min(progress.total);
            } else {
                progress.completed = completed;
                progress.total = total;
            }
            progress.entry = Self::display_entry(phase, entry, progress.entries);
            if phase == "restoring" {
                progress.cancellable = false;
            }
        }
        !self.cancellation_requested()
    }

    fn report_boundary(&self, phase: &str, entry: usize) -> bool {
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            progress.entry = Self::display_entry(phase, entry, progress.entries);
            if phase == "restoring" {
                progress.cancellable = false;
            }
        }
        !self.cancellation_requested()
    }

    fn display_entry(phase: &str, entry: usize, entries: u64) -> u64 {
        if phase == "restoring" && entries > 0 {
            entries.saturating_sub(entry as u64)
        } else {
            entry as u64 + 1
        }
    }

    pub(super) fn event(&self, event: InstallEvent) -> InstallControl {
        if matches!(event, InstallEvent::State(TransactionState::Committing)) {
            // Nothing has been replaced yet. Either the cancellation wins and the game is not
            // touched, or the change goes on and can no longer be cancelled.
            let continue_commit = self.seal_cancellation();
            if continue_commit {
                self.set_cancellable(false);
            }
            self.report_boundary("committing", 0);
            return if continue_commit {
                InstallControl::Continue
            } else {
                InstallControl::Cancel
            };
        }
        if matches!(event, InstallEvent::State(TransactionState::RollingBack)) {
            self.force_seal_cancellation();
        }
        let keep = match event {
            InstallEvent::Bytes {
                phase,
                entry,
                completed,
                total,
            } => self.report_bytes(phase, entry, completed, total),
            InstallEvent::State(TransactionState::RollingBack) => {
                self.report_boundary("restoring", 0)
            }
            InstallEvent::State(TransactionState::Committed) => self.report_terminal("committed"),
            InstallEvent::State(TransactionState::RolledBack) => self.report_terminal("restoring"),
            InstallEvent::State(state) => {
                self.report_boundary(&format!("{state:?}").to_lowercase(), 0)
            }
            InstallEvent::BeforeRestore(entry) | InstallEvent::AfterRestore(entry) => {
                self.report_boundary("restoring", entry)
            }
            InstallEvent::BeforeReplace(entry) | InstallEvent::AfterReplace(entry) => {
                self.report_boundary("committing", entry)
            }
        };
        if keep {
            InstallControl::Continue
        } else {
            InstallControl::Cancel
        }
    }

    pub(super) fn report_terminal(&self, phase: &str) -> bool {
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            if progress.entries > 0 {
                progress.entry = progress.entries;
                progress.completed = progress.total;
            }
        }
        !self.cancellation_requested()
    }
}

pub(super) struct Running(pub(super) tauri::AppHandle);

impl Drop for Running {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.0.state::<Jobs>().0.lock() {
            *slot = None;
        }
    }
}
