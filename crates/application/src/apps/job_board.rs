//! The jobs running or recently finished, their logs, and the one-job-per-app lock.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppEvent, AppEvents, AppId, AppLabel, EventStream, Job, JobId, JobKind, JobLog, JobLogEvent, JobLogFeed,
    JobLogLevel, JobLogLine, JobPhase,
};

pub use super::job_handle::JobHandle;

/// Finished jobs kept for the job list.
pub(super) const KEEP: usize = 50;

/// Every job of this server run. One job per app at a time: a second one
/// on the same app is refused with `Conflict` until the first finishes.
pub struct JobBoard {
    state: Mutex<BoardState>,
    next_id: AtomicU64,
    events: Arc<dyn AppEvents>,
    logs: Arc<dyn JobLogFeed>,
}

/// A job with the lines it wrote.
struct Entry {
    job: Job,
    log: JobLog,
}

#[derive(Default)]
struct BoardState {
    jobs: VecDeque<Entry>,
    busy: HashSet<AppId>,
}

impl std::fmt::Debug for JobBoard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobBoard").finish_non_exhaustive()
    }
}

/// Excludes a control action or a policy write from running concurrently with an app job.
pub(super) struct AppReservation(Arc<JobBoard>, AppId);

impl Drop for AppReservation {
    fn drop(&mut self) {
        self.0.lock().busy.remove(&self.1);
    }
}

impl JobBoard {
    pub(super) fn reserve(self: &Arc<Self>, app: &AppId) -> Result<AppReservation, DomainError> {
        if !self.lock().busy.insert(app.clone()) {
            return Err(DomainError::conflict("app_busy", "an app job is in progress").with("app", app));
        }
        Ok(AppReservation(self.clone(), app.clone()))
    }

    /// A board that announces jobs on `events` and their log lines on `logs`.
    pub fn new(events: Arc<dyn AppEvents>, logs: Arc<dyn JobLogFeed>) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::default(),
            next_id: AtomicU64::new(1),
            events,
            logs,
        })
    }

    /// Claims `app` for a new job shown as `label`. The claim ends when the handle is dropped.
    pub fn start(
        self: &Arc<Self>,
        app: &AppId,
        kind: JobKind,
        label: AppLabel,
    ) -> Result<JobHandle, DomainError> {
        let job = {
            let mut state = self.lock();
            if !state.busy.insert(app.clone()) {
                let message = format!("{app} is busy with another operation");
                return Err(DomainError::conflict("app_busy", message).with("app", app));
            }
            tracing::info!(app = %app, kind = ?kind, "app job started");
            let job = Job {
                id: JobId(self.next_id.fetch_add(1, Ordering::Relaxed)),
                app_id: app.clone(),
                label,
                kind,
                phase: JobPhase::Queued,
                progress: 0.0,
                bytes_done: 0,
                bytes_total: 0,
                message: String::new(),
                error: None,
                error_code: None,
                error_params: Vec::new(),
            };
            state.jobs.push_back(Entry {
                job: job.clone(),
                log: JobLog::default(),
            });
            prune(&mut state.jobs);
            job
        };
        self.events.publish(AppEvent::Job(job.clone()));
        let what = format!("{} of {} started", kind_word(kind), job.label.name);
        self.write(job.id, JobLogLevel::Info, &what);
        Ok(JobHandle::new(self.clone(), job.id, job.app_id))
    }

    /// Jobs newest first.
    pub fn list(&self) -> Vec<Job> {
        self.lock().jobs.iter().rev().map(|e| e.job.clone()).collect()
    }

    /// Job `id`, while the board keeps it.
    pub fn get(&self, id: JobId) -> Option<Job> {
        self.lock()
            .jobs
            .iter()
            .find(|e| e.job.id == id)
            .map(|e| e.job.clone())
    }

    /// The newest job of `app`, running or not.
    pub fn latest(&self, app: &AppId) -> Option<Job> {
        let state = self.lock();
        state
            .jobs
            .iter()
            .rev()
            .find(|e| &e.job.app_id == app)
            .map(|e| e.job.clone())
    }

    /// Job `id` with its log lines after `seq` (`0` for all), while the board keeps it.
    pub fn log_since(&self, id: JobId, seq: u64) -> Option<(Job, Vec<JobLogLine>)> {
        let state = self.lock();
        let entry = state.jobs.iter().find(|e| e.job.id == id)?;
        Some((entry.job.clone(), entry.log.since(seq)))
    }

    /// Log lines of every job from now on.
    pub fn watch_logs(&self) -> EventStream<JobLogEvent> {
        self.logs.subscribe()
    }

    fn lock(&self) -> MutexGuard<'_, BoardState> {
        // A panic while holding the lock leaves plain data behind; keep going.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds a line to job `id`'s log and announces it.
    pub(super) fn write(&self, id: JobId, level: JobLogLevel, text: &str) {
        let line = {
            let mut state = self.lock();
            let Some(entry) = state.jobs.iter_mut().find(|e| e.job.id == id) else {
                return;
            };
            entry.log.push(SystemTime::now(), level, text)
        };
        self.logs.publish(JobLogEvent::Line { job: id, line });
    }

    /// Applies `change` to job `id` and publishes it when `change` says so.
    /// A job that becomes final also closes its log feed.
    pub(super) fn update(&self, id: JobId, change: impl FnOnce(&mut Job) -> bool) {
        let snapshot = {
            let mut state = self.lock();
            let Some(entry) = state.jobs.iter_mut().find(|e| e.job.id == id) else {
                return;
            };
            let was_final = entry.job.phase.is_final();
            change(&mut entry.job).then(|| (entry.job.clone(), !was_final && entry.job.phase.is_final()))
        };
        if let Some((job, ended)) = snapshot {
            self.events.publish(AppEvent::Job(job));
            if ended {
                self.logs.publish(JobLogEvent::Ended { job: id });
            }
        }
    }

    /// Frees `app` for the next job.
    pub(super) fn release(&self, app: &AppId) {
        self.lock().busy.remove(app);
    }
}

/// Drops the oldest finished jobs beyond `KEEP`; running ones always stay.
fn prune(jobs: &mut VecDeque<Entry>) {
    while jobs.len() > KEEP {
        match jobs.iter().position(|e| e.job.phase.is_final()) {
            Some(i) => drop(jobs.remove(i)),
            None => break,
        }
    }
}

/// How the first log line names a job.
fn kind_word(kind: JobKind) -> &'static str {
    match kind {
        JobKind::Install => "Install",
        JobKind::Update => "Update",
        JobKind::Rollback => "Rollback",
        JobKind::Reconfigure => "Settings change",
        JobKind::Remove => "Removal",
    }
}
