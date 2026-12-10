use std::pin::Pin;

use futures_core::Stream;

use super::{ImportJob, ImportJobId};

/// Snapshots of one job: the current one first, then each change, ending
/// after a finished snapshot.
pub type JobStream = Pin<Box<dyn Stream<Item = ImportJob> + Send>>;

/// Port: the live state of queued and running jobs, for lists and SSE.
pub trait ImportProgressHub: Send + Sync {
    /// Replaces the latest snapshot of `job.id`.
    fn publish(&self, job: &ImportJob);
    /// Starts tracking `job` unless it is tracked already; never replaces a
    /// newer snapshot. Lets a watcher subscribe before the first `publish`.
    fn track(&self, job: &ImportJob);
    /// The latest snapshot, while the job is tracked.
    fn latest(&self, id: ImportJobId) -> Option<ImportJob>;
    /// Follows a tracked job; `None` once it is no longer tracked.
    fn watch(&self, id: ImportJobId) -> Option<JobStream>;
    /// Stops tracking a finished job; open streams still get its last snapshot.
    fn finish(&self, id: ImportJobId);
}
