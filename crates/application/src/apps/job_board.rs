//! The jobs running or recently finished, and the one-job-per-app lock.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lar_domain::DomainError;
use lar_domain::apps::{AppEvent, AppEvents, AppId, Job, JobId, JobKind, JobPhase, PullProgress};

/// Finished jobs kept for the job list.
const KEEP: usize = 50;
/// Smallest progress change worth an event, so pulls do not flood the UI.
const PROGRESS_STEP: f32 = 0.01;

/// Every job of this server run. One job per app at a time: a second one
/// on the same app is refused with `Conflict` until the first finishes.
pub struct JobBoard {
    state: Mutex<BoardState>,
    next_id: AtomicU64,
    events: Arc<dyn AppEvents>,
}

#[derive(Default)]
struct BoardState {
    jobs: VecDeque<Job>,
    busy: HashSet<AppId>,
}

impl std::fmt::Debug for JobBoard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobBoard").finish_non_exhaustive()
    }
}

impl JobBoard {
    pub fn new(events: Arc<dyn AppEvents>) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::default(),
            next_id: AtomicU64::new(1),
            events,
        })
    }

    /// Claims `app` for a new job. The claim ends when the handle is dropped.
    pub fn start(self: &Arc<Self>, app: &AppId, kind: JobKind) -> Result<JobHandle, DomainError> {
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
            state.jobs.push_back(job.clone());
            prune(&mut state.jobs);
            job
        };
        self.events.publish(AppEvent::Job(job.clone()));
        Ok(JobHandle {
            board: self.clone(),
            id: job.id,
            app: job.app_id,
        })
    }

    /// Jobs newest first.
    pub fn list(&self) -> Vec<Job> {
        self.lock().jobs.iter().rev().cloned().collect()
    }

    fn lock(&self) -> MutexGuard<'_, BoardState> {
        // A panic while holding the lock leaves plain data behind; keep going.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Applies `change` to job `id` and publishes it when `publish` says so.
    fn update(&self, id: JobId, change: impl FnOnce(&mut Job) -> bool) {
        let snapshot = {
            let mut state = self.lock();
            let Some(job) = state.jobs.iter_mut().find(|j| j.id == id) else {
                return;
            };
            change(job).then(|| job.clone())
        };
        if let Some(job) = snapshot {
            self.events.publish(AppEvent::Job(job));
        }
    }
}

/// Drops the oldest finished jobs beyond `KEEP`; running ones always stay.
fn prune(jobs: &mut VecDeque<Job>) {
    while jobs.len() > KEEP {
        match jobs.iter().position(|j| j.phase.is_final()) {
            Some(i) => drop(jobs.remove(i)),
            None => break,
        }
    }
}

/// A running job. Reports its progress and frees the app when dropped; a job
/// dropped before `finish` is marked failed, so nothing stays "running" forever.
pub struct JobHandle {
    board: Arc<JobBoard>,
    id: JobId,
    app: AppId,
}

impl std::fmt::Debug for JobHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobHandle").field("id", &self.id).finish()
    }
}

impl JobHandle {
    pub fn id(&self) -> JobId {
        self.id
    }

    pub fn app(&self) -> &AppId {
        &self.app
    }

    /// Moves the job to `phase` with a message for people.
    pub fn phase(&self, phase: JobPhase, message: impl Into<String>) {
        let message = message.into();
        self.board.update(self.id, |j| {
            j.phase = phase;
            j.message = message;
            true
        });
    }

    /// Records pull progress: `step` of `steps` images, with this image's bytes.
    pub fn pull_progress(&self, step: usize, steps: usize, bytes: PullProgress) {
        let image_share = if bytes.total == 0 {
            0.0
        } else {
            bytes.done as f32 / bytes.total as f32
        };
        let progress = ((step as f32 + image_share.min(1.0)) / steps.max(1) as f32).min(1.0);
        self.board.update(self.id, |j| {
            j.bytes_done = bytes.done;
            j.bytes_total = bytes.total;
            let moved = progress - j.progress >= PROGRESS_STEP;
            if moved {
                j.progress = progress;
            }
            moved
        });
    }

    /// Ends the job with its outcome and frees the app.
    pub fn finish(self, outcome: Result<(), DomainError>) {
        match &outcome {
            Ok(()) => tracing::info!(app = %self.app, "app job done"),
            Err(e) => tracing::warn!(app = %self.app, error = %e, "app job failed"),
        }
        self.board.update(self.id, |j| {
            match outcome {
                Ok(()) => {
                    j.phase = JobPhase::Done;
                    j.progress = 1.0;
                    j.message.clear();
                }
                Err(e) => {
                    j.phase = JobPhase::Failed;
                    j.error = Some(e.to_string());
                    if let DomainError::Rule { code, params, .. } = e {
                        j.error_code = Some(code);
                        j.error_params = params;
                    }
                }
            }
            true
        });
    }
}

impl Drop for JobHandle {
    fn drop(&mut self) {
        self.board.update(self.id, |j| {
            let unfinished = !j.phase.is_final();
            if unfinished {
                j.phase = JobPhase::Failed;
                j.error = Some("the job was interrupted".into());
                j.error_code = Some("app_job_interrupted");
            }
            unfinished
        });
        self.board.lock().busy.remove(&self.app);
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::Events;
    use super::*;

    fn id(s: &str) -> AppId {
        AppId::parse(s).unwrap()
    }

    #[test]
    fn one_job_per_app_until_the_handle_goes() {
        let board = JobBoard::new(Arc::new(Events::default()));
        let first = board.start(&id("a"), JobKind::Install).unwrap();
        assert!(matches!(
            board.start(&id("a"), JobKind::Remove),
            Err(DomainError::Rule { code: "app_busy", .. })
        ));
        let other = board.start(&id("b"), JobKind::Install).unwrap();
        first.finish(Ok(()));
        board.start(&id("a"), JobKind::Remove).unwrap().finish(Ok(()));
        drop(other);
        let phases: Vec<_> = board
            .list()
            .iter()
            .map(|j| (j.app_id.to_string(), j.phase))
            .collect();
        assert_eq!(
            phases,
            [
                ("a".into(), JobPhase::Done),
                ("b".into(), JobPhase::Failed),
                ("a".into(), JobPhase::Done)
            ]
        );
    }

    #[test]
    fn failures_keep_the_rule_code_and_params() {
        let board = JobBoard::new(Arc::new(Events::default()));
        let rule = DomainError::conflict("app_port_in_use", "port 80 is in use").with("port", 80);
        board.start(&id("a"), JobKind::Install).unwrap().finish(Err(rule));
        drop(board.start(&id("b"), JobKind::Install).unwrap());
        let jobs = board.list();
        let of = |app: &str| jobs.iter().find(|j| j.app_id.as_str() == app).unwrap();
        assert_eq!(of("a").error.as_deref(), Some("port 80 is in use"));
        assert_eq!(of("a").error_code, Some("app_port_in_use"));
        assert_eq!(of("a").error_params, [("port", "80".to_owned())]);
        assert_eq!(of("b").error_code, Some("app_job_interrupted"));
    }

    #[test]
    fn progress_events_are_throttled() {
        let events = Arc::new(Events::default());
        let board = JobBoard::new(events.clone());
        let job = board.start(&id("a"), JobKind::Install).unwrap();
        for done in 0..=1000 {
            job.pull_progress(0, 2, PullProgress { done, total: 1000 });
        }
        let sent = events.sent.lock().unwrap().len();
        assert!((45..=52).contains(&sent), "{sent} events");
        assert!((board.list()[0].progress - 0.5).abs() < 0.011);
    }

    #[test]
    fn finished_jobs_are_pruned_running_ones_kept() {
        let board = JobBoard::new(Arc::new(Events::default()));
        let running = board.start(&id("keep"), JobKind::Install).unwrap();
        for n in 0..60 {
            board
                .start(&id(&format!("a{n}")), JobKind::Install)
                .unwrap()
                .finish(Ok(()));
        }
        let list = board.list();
        assert_eq!(list.len(), KEEP);
        assert!(list.iter().any(|j| j.id == running.id()));
    }
}
