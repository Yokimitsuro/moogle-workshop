use moogle_repository_import::DetachedRepository;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager as _};
use tempfile::TempDir;

pub(crate) const CANCELLED: &str = "operation_cancelled";

pub(super) fn request_cancellation(state: &AtomicU8) -> bool {
    state
        .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
        || state.load(Ordering::Acquire) == 1
}

pub(super) fn begin_commit(state: &AtomicU8) -> Result<(), String> {
    state
        .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire)
        .map(|_| ())
        .map_err(|_| CANCELLED.to_owned())
}

#[derive(Default)]
pub struct Jobs(Mutex<Option<Active>>);

struct Active {
    id: String,
    state: Arc<AtomicU8>,
    must_finish: bool,
}

impl Jobs {
    pub(crate) fn is_busy(&self) -> bool {
        self.0.lock().map_or(true, |active| active.is_some())
    }

    /// Whether closing now would leave something halfway that nobody cleans.
    pub(crate) fn must_finish(&self) -> bool {
        let active = self.0.lock();
        active.map_or(true, |active| {
            active.as_ref().is_some_and(|job| job.must_finish)
        })
    }
}

pub(crate) struct Job {
    app: tauri::AppHandle,
    pub(super) id: String,
    state: Arc<AtomicU8>,
}

pub struct PendingReview {
    pub(super) _directory: TempDir,
    pub(super) repository: DetachedRepository,
    pub(super) kind: String,
}

pub type Pending = Mutex<Option<PendingReview>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    operation_id: String,
    stage: String,
    completed: u64,
    total: Option<u64>,
    cancellable: bool,
}

impl Job {
    pub(crate) fn start(app: &tauri::AppHandle, id: String) -> Result<Self, String> {
        if id.len() != 36
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        {
            return Err("Invalid operation ID".into());
        }
        let jobs = app.state::<Jobs>();
        let mut active = jobs.0.lock().map_err(|error| error.to_string())?;
        if active.is_some() {
            return Err("Ya hay una importación en curso.".into());
        }
        let state = Arc::new(AtomicU8::new(0));
        *active = Some(Active {
            id: id.clone(),
            state: state.clone(),
            must_finish: false,
        });
        let job = Self {
            app: app.clone(),
            id,
            state,
        };
        job.progress("starting", 0, None);
        Ok(job)
    }

    /// The application waits for this one to close.
    pub(crate) fn keep_open(&self) {
        let jobs = self.app.state::<Jobs>();
        if let Ok(mut active) = jobs.0.lock()
            && let Some(active) = active.as_mut()
        {
            active.must_finish = true;
        }
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        if self.state.load(Ordering::Acquire) == 1 {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }

    /// Cancellation and publication are mutually exclusive atomic transitions.
    pub(crate) fn commit(&self) -> Result<(), String> {
        begin_commit(&self.state)?;
        self.progress("saving", 0, None);
        Ok(())
    }

    pub(crate) fn progress(&self, stage: &str, completed: u64, total: Option<u64>) {
        let _ = self.app.emit(
            "mod-operation-progress",
            Progress {
                operation_id: self.id.clone(),
                stage: stage.to_owned(),
                completed,
                total,
                cancellable: self.state.load(Ordering::Acquire) == 0,
            },
        );
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Ok(mut active) = self.app.state::<Jobs>().0.lock()
            && active.as_ref().is_some_and(|value| value.id == self.id)
        {
            *active = None;
        }
    }
}

#[tauri::command]
pub fn cancel_mod_operation(app: tauri::AppHandle, operation_id: String) -> Result<bool, String> {
    let jobs = app.state::<Jobs>();
    let active = jobs.0.lock().map_err(|error| error.to_string())?;
    Ok(active
        .as_ref()
        .filter(|job| job.id == operation_id)
        .is_some_and(|job| request_cancellation(&job.state)))
}
