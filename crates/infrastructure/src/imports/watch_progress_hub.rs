use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures_util::stream;
use lar_domain::imports::{ImportJob, ImportJobId, ImportProgressHub, JobStream};
use tokio::sync::watch;

/// One `watch` channel per tracked job: publishing replaces the snapshot, so a
/// slow SSE client only ever skips intermediate states, never blocks the worker.
#[derive(Debug, Clone, Default)]
pub struct WatchProgressHub(Arc<Mutex<HashMap<ImportJobId, watch::Sender<ImportJob>>>>);

impl WatchProgressHub {
    fn lock(&self) -> MutexGuard<'_, HashMap<ImportJobId, watch::Sender<ImportJob>>> {
        // Every update is a single map operation, so a poisoned map is consistent.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ImportProgressHub for WatchProgressHub {
    fn publish(&self, job: &ImportJob) {
        let mut jobs = self.lock();
        match jobs.get(&job.id) {
            Some(tx) => {
                tx.send_replace(job.clone());
            }
            None => {
                jobs.insert(job.id, watch::Sender::new(job.clone()));
            }
        }
    }

    fn track(&self, job: &ImportJob) {
        self.lock()
            .entry(job.id)
            .or_insert_with(|| watch::Sender::new(job.clone()));
    }

    fn latest(&self, id: ImportJobId) -> Option<ImportJob> {
        self.lock().get(&id).map(|tx| tx.borrow().clone())
    }

    fn watch(&self, id: ImportJobId) -> Option<JobStream> {
        let rx = self.lock().get(&id)?.subscribe();
        // State: the receiver, and whether the last item sent was final.
        let snapshots = stream::unfold((rx, true, false), |(mut rx, first, ended)| async move {
            if ended || (!first && rx.changed().await.is_err()) {
                return None;
            }
            let job = rx.borrow_and_update().clone();
            let finished = job.status.is_finished();
            Some((job, (rx, false, finished)))
        });
        Some(Box::pin(snapshots))
    }

    fn finish(&self, id: ImportJobId) {
        // Dropping the sender ends open streams after they read the last snapshot.
        self.lock().remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use futures_util::StreamExt;
    use lar_domain::files::RelativePath;
    use lar_domain::imports::{ImportFilter, ImportMode, ImportProgress, ImportRequest, JobStatus, Organize};

    use super::*;

    fn job(status: JobStatus, done: u64) -> ImportJob {
        ImportJob {
            id: 1,
            request: ImportRequest::new(
                RelativePath::parse("a").unwrap(),
                RelativePath::parse("b").unwrap(),
                ImportMode::Copy,
                ImportFilter::All,
                Organize::None,
                false,
            )
            .unwrap(),
            status,
            progress: ImportProgress {
                files_done: done,
                ..ImportProgress::default()
            },
            created_at: SystemTime::UNIX_EPOCH,
            started_at: None,
            finished_at: None,
        }
    }

    #[tokio::test]
    async fn streams_current_then_changes_and_ends_after_the_final_one() {
        let hub = WatchProgressHub::default();
        assert!(hub.watch(1).is_none());
        hub.publish(&job(JobStatus::Running, 0));
        let mut stream = hub.watch(1).unwrap();
        assert_eq!(stream.next().await.unwrap().progress.files_done, 0);
        hub.publish(&job(JobStatus::Running, 1));
        assert_eq!(stream.next().await.unwrap().progress.files_done, 1);
        hub.publish(&job(JobStatus::Running, 2));
        hub.publish(&job(JobStatus::Done, 3));
        hub.finish(1);
        // The slow reader skips state 2 but always sees the final one.
        assert_eq!(stream.next().await.unwrap().status, JobStatus::Done);
        assert!(stream.next().await.is_none());
        assert!(hub.latest(1).is_none() && hub.watch(1).is_none());
    }

    #[tokio::test]
    async fn tracking_never_replaces_a_newer_snapshot() {
        let hub = WatchProgressHub::default();
        hub.track(&job(JobStatus::Queued, 0));
        let mut stream = hub.watch(1).unwrap();
        assert_eq!(stream.next().await.unwrap().status, JobStatus::Queued);
        hub.publish(&job(JobStatus::Running, 1));
        hub.track(&job(JobStatus::Queued, 0));
        assert_eq!(hub.latest(1).unwrap().status, JobStatus::Running);
        hub.publish(&job(JobStatus::Done, 2));
        hub.finish(1);
        assert_eq!(stream.next().await.unwrap().status, JobStatus::Done);
        assert!(stream.next().await.is_none());
    }
}
