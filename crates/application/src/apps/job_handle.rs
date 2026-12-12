//! A running job, as the work it does sees it: phases, progress and log lines.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, JobId, JobLogLevel, JobPhase, PullProgress};

use super::job_board::JobBoard;

/// Smallest progress change worth an event, so pulls do not flood the UI.
const PROGRESS_STEP: f32 = 0.01;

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
    pub(super) fn new(board: Arc<JobBoard>, id: JobId, app: AppId) -> Self {
        Self { board, id, app }
    }

    pub fn id(&self) -> JobId {
        self.id
    }

    pub fn app(&self) -> &AppId {
        &self.app
    }

    /// Moves the job to `phase` with a message for people, which also goes to its log.
    pub fn phase(&self, phase: JobPhase, message: impl Into<String>) {
        let message = message.into();
        let mut logged = None;
        self.board.update(self.id, |j| {
            if j.phase != phase || j.message != message {
                logged = Some(message.clone());
            }
            // A downloaded image can be at 100% while the UI still starts.
            // Zero selects the indeterminate progress indicator.
            if phase == JobPhase::Preparing {
                j.progress = 0.0;
            }
            j.phase = phase;
            j.message = message;
            true
        });
        if let Some(text) = logged.filter(|t| !t.is_empty()) {
            self.log(JobLogLevel::Info, &text);
        }
    }

    /// Adds a line to the job's log. Never pass environment values or secrets.
    pub fn log(&self, level: JobLogLevel, text: &str) {
        self.board.write(self.id, level, text);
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
            Ok(()) => {
                tracing::info!(app = %self.app, "app job done");
                self.log(JobLogLevel::Info, "Done");
            }
            Err(e) => {
                tracing::warn!(app = %self.app, error = %e, "app job failed");
                self.log(JobLogLevel::Error, &format!("Failed: {e}"));
            }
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
        let unfinished = self.board.get(self.id).is_some_and(|j| !j.phase.is_final());
        if unfinished {
            self.log(JobLogLevel::Error, "The job was interrupted");
        }
        self.board.update(self.id, |j| {
            let unfinished = !j.phase.is_final();
            if unfinished {
                j.phase = JobPhase::Failed;
                j.error = Some("the job was interrupted".into());
                j.error_code = Some("app_job_interrupted");
            }
            unfinished
        });
        self.board.release(&self.app);
    }
}
