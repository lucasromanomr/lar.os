use lar_domain::DomainError;
use lar_domain::imports::{ImportJob, ImportRequest, JobStatus};

use super::ImportDeps;

/// Use case: save an import job and queue it for the worker.
#[derive(Debug, Clone)]
pub struct SubmitImport {
    deps: ImportDeps,
}

impl SubmitImport {
    /// Wires the use case to its ports.
    pub fn new(deps: ImportDeps) -> Self {
        Self { deps }
    }

    /// Checks the folders on disk, saves the job as queued and hands it to the
    /// worker. When the queue is full the job is saved as failed and the
    /// `Conflict` is returned.
    pub async fn execute(&self, request: ImportRequest) -> Result<ImportJob, DomainError> {
        let d = &self.deps;
        d.files.check(&request.source, &request.destination).await?;
        let mut job = d.store.insert(&request, d.clock.now()).await?;
        d.cancels.signal(job.id);
        d.hub.publish(&job);
        if let Err(e) = d.queue.enqueue(job.id) {
            job.status = JobStatus::Failed;
            job.finished_at = Some(d.clock.now());
            job.progress.fail(e.to_string());
            d.store.save(&job).await?;
            d.hub.publish(&job);
            d.hub.finish(job.id);
            d.cancels.remove(job.id);
            return Err(e);
        }
        Ok(job)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::imports::ImportJobStore;

    use super::*;
    use crate::imports::fakes::{Fx, request};

    #[tokio::test]
    async fn saves_tracks_and_queues() {
        let fx = Fx::default();
        let job = SubmitImport::new(fx.deps()).execute(request()).await.unwrap();
        assert_eq!(job.status, JobStatus::Queued);
        assert_eq!(fx.queue.ids(), [job.id]);
        assert_eq!(fx.hub.latest_status(job.id), Some(JobStatus::Queued));
    }

    #[tokio::test]
    async fn a_full_queue_fails_the_job() {
        let fx = Fx::default();
        fx.queue.fill();
        let err = SubmitImport::new(fx.deps()).execute(request()).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
        let saved = fx.store.list().await.unwrap();
        assert_eq!(saved[0].status, JobStatus::Failed);
    }

    #[tokio::test]
    async fn missing_folders_save_nothing() {
        let fx = Fx::default();
        fx.files.refuse_check();
        assert!(SubmitImport::new(fx.deps()).execute(request()).await.is_err());
        assert!(fx.store.list().await.unwrap().is_empty());
    }
}
