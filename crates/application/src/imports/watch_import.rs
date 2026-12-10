use futures_util::stream;
use lar_domain::DomainError;
use lar_domain::imports::{ImportJob, ImportJobId, JobStream};

use super::ImportDeps;

/// Use case: follow a job's progress until it finishes.
#[derive(Debug, Clone)]
pub struct WatchImport {
    deps: ImportDeps,
}

impl WatchImport {
    /// Wires the use case to its ports.
    pub fn new(deps: ImportDeps) -> Self {
        Self { deps }
    }

    /// Live snapshots for a tracked job; a single stored snapshot for a
    /// finished one; `NotFound` for an unknown id.
    ///
    /// A job can be saved but not yet published (submit is between the two),
    /// or finish while it is looked up. So an unfinished stored job is tracked
    /// from its stored snapshot before subscribing, and the store is read once
    /// more: if it finished meanwhile, its end is published here. The worker
    /// saves before it stops tracking, so one of the two always ends the stream.
    pub async fn execute(&self, id: ImportJobId) -> Result<JobStream, DomainError> {
        let d = &self.deps;
        if let Some(live) = d.hub.watch(id) {
            return Ok(live);
        }
        let job = self.stored(id).await?;
        if job.status.is_finished() {
            return Ok(Box::pin(stream::once(async move { job })));
        }
        d.hub.track(&job);
        let live = d.hub.watch(id);
        let now = self.stored(id).await?;
        if now.status.is_finished() {
            d.hub.publish(&now);
            d.hub.finish(id);
        }
        Ok(live.unwrap_or_else(|| Box::pin(stream::once(async move { now }))))
    }

    async fn stored(&self, id: ImportJobId) -> Result<ImportJob, DomainError> {
        self.deps
            .store
            .get(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("import".into()))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lar_domain::imports::{ImportJobStore, JobStatus};

    use super::*;
    use crate::imports::fakes::{Fx, request};

    #[tokio::test]
    async fn an_unpublished_job_is_tracked_so_its_updates_reach_the_watcher() {
        let fx = Fx::default();
        // Saved, but submit has not published it yet.
        let job = fx
            .store
            .insert(&request(), std::time::SystemTime::UNIX_EPOCH)
            .await
            .unwrap();
        let _stream = WatchImport::new(fx.deps()).execute(job.id).await.unwrap();
        assert_eq!(fx.hub.latest_status(job.id), Some(JobStatus::Queued));
        assert!(!fx.hub.is_finished(job.id));
    }

    #[tokio::test]
    async fn a_finished_job_is_one_snapshot_and_never_tracked() {
        let fx = Fx::default();
        let mut job = fx
            .store
            .insert(&request(), std::time::SystemTime::UNIX_EPOCH)
            .await
            .unwrap();
        job.status = JobStatus::Done;
        fx.store.save(&job).await.unwrap();
        let _stream = WatchImport::new(fx.deps()).execute(job.id).await.unwrap();
        assert_eq!(fx.hub.latest_status(job.id), None);
    }

    #[tokio::test]
    async fn unknown_jobs_are_not_found() {
        let fx = Fx::default();
        assert!(matches!(
            WatchImport::new(fx.deps()).execute(42).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
