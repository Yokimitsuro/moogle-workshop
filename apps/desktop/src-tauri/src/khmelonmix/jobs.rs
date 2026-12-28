use moogle_domain::TransactionId;
use moogle_transaction::{InstallControl, InstallEvent, TransactionState};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::Manager;

use super::Result;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub(super) operation_id: String,
    pub(super) phase: String,
    pub(super) completed: u64,
    pub(super) total: u64,
    pub(super) cancellable: bool,
}

pub(super) struct Job {
    pub(super) cancel: AtomicBool,
    pub(super) must_finish: AtomicBool,
    pub(super) progress: Mutex<Progress>,
}

#[derive(Default)]
pub struct Jobs(pub(super) Mutex<Option<Arc<Job>>>);

impl Jobs {
    pub fn busy(&self) -> bool {
        self.0.lock().map_or(true, |slot| slot.is_some())
    }
}

impl Job {
    /// Starts taking out the previous files. Stopping after this point would
    /// leave the player without a program that was working, so cancelling ends.
    pub(super) fn begin_replacing(&self) -> Result<()> {
        if !self.report("restoring", 0, 0) {
            return Err("KHMelonMix installation cancelled".into());
        }
        self.must_finish.store(true, Ordering::Release);
        Ok(())
    }

    pub(super) fn report(&self, phase: &str, completed: u64, total: u64) -> bool {
        let must_finish = self.must_finish.load(Ordering::Acquire);
        if let Ok(mut progress) = self.progress.lock() {
            progress.phase = phase.into();
            progress.completed = completed;
            progress.total = total;
            progress.cancellable = phase != "restoring" && !must_finish;
        }
        must_finish || !self.cancel.load(Ordering::Acquire)
    }

    pub(super) fn event(&self, event: InstallEvent) -> InstallControl {
        let keep_running = match event {
            InstallEvent::Bytes {
                phase,
                completed,
                total,
                ..
            } => self.report(phase, completed, total),
            InstallEvent::State(TransactionState::RollingBack)
            | InstallEvent::BeforeRestore(_)
            | InstallEvent::AfterRestore(_) => self.report("restoring", 0, 0),
            InstallEvent::State(state) => {
                self.report(&format!("{state:?}").to_ascii_lowercase(), 0, 0)
            }
            InstallEvent::BeforeReplace(_) | InstallEvent::AfterReplace(_) => {
                self.report("committing", 0, 0)
            }
        };
        if keep_running {
            InstallControl::Continue
        } else {
            InstallControl::Cancel
        }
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

pub(super) fn start_job(
    app: &tauri::AppHandle,
    operation_id: String,
    phase: &str,
) -> Result<Arc<Job>> {
    operation_id
        .parse::<TransactionId>()
        .map_err(|error| error.to_string())?;
    if app.state::<crate::play::Jobs>().busy() {
        return Err("A profile installation is already running".into());
    }
    let job = Arc::new(Job {
        cancel: AtomicBool::new(false),
        must_finish: AtomicBool::new(false),
        progress: Mutex::new(Progress {
            operation_id,
            phase: phase.into(),
            completed: 0,
            total: 0,
            cancellable: true,
        }),
    });
    let jobs = app.state::<Jobs>();
    let mut slot = jobs.0.lock().map_err(|error| error.to_string())?;
    if slot.is_some() {
        return Err("A KHMelonMix operation is already running".into());
    }
    *slot = Some(job.clone());
    Ok(job)
}
