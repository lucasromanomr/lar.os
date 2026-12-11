//! What a failed start leaves in the job log: the last lines each container
//! wrote. Compose only says that a container is unhealthy or exited; the
//! reason is in the container's own output, which is gone once the failed
//! install is cleaned up.

use futures_util::StreamExt;
use lar_domain::apps::{JobLogLevel, LogQuery, LogTail};

use super::{AppsRuntime, JobHandle};

/// Lines read from each container of a failed start.
const TAIL_LINES: u32 = 20;
/// Longest container output copied into the job log, whatever the number of
/// containers, so one chatty app cannot push the rest of the log out.
const MAX_LINES: usize = 120;

impl AppsRuntime {
    /// Copies the last lines each container of the job's app wrote into the
    /// job log. Best effort: a failure here is logged and ignored, because the
    /// start already failed for its own reason.
    pub(super) async fn log_container_output(&self, job: &JobHandle) {
        let id = job.app();
        let Ok(tail) = LogTail::new(TAIL_LINES) else {
            return;
        };
        let query = LogQuery { tail, follow: false };
        let lines = match self.engine.logs(&id.project(), query).await {
            Ok(lines) => lines,
            Err(e) => {
                tracing::warn!(app = %id, error = %e, "reading container output after a failed start");
                return;
            }
        };
        job.log(JobLogLevel::Warn, "Last lines the containers wrote:");
        let mut lines = lines.take(MAX_LINES);
        while let Some(line) = lines.next().await {
            match line {
                Ok(line) => job.log(
                    JobLogLevel::Warn,
                    &format!("[{}] {}", line.service, line.text.trim_end()),
                ),
                Err(e) => {
                    tracing::warn!(app = %id, error = %e, "reading container output after a failed start");
                    break;
                }
            }
        }
    }
}
