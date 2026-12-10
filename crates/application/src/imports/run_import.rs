use lar_domain::DomainError;
use lar_domain::imports::{CancelSignal, ImportJob, ImportJobId, JobStatus, Organize, plan};

use super::ImportDeps;
use super::transfer_one::{Outcome, transfer_one};

/// Use case: run one job from start to end. Called by the single worker, so
/// jobs never run side by side.
#[derive(Debug, Clone)]
pub struct RunImport {
    deps: ImportDeps,
}

impl RunImport {
    /// Wires the use case to its ports.
    pub fn new(deps: ImportDeps) -> Self {
        Self { deps }
    }

    /// Scans, plans and transfers file by file. A failing file is recorded and
    /// the job goes on; a failing scan fails the job. Never returns an error:
    /// the outcome is the job's final status, saved and published.
    pub async fn execute(&self, id: ImportJobId) {
        let d = &self.deps;
        let mut job = match d.store.get(id).await {
            Ok(Some(job)) if !job.status.is_finished() => job,
            Ok(_) => return,
            Err(e) => return tracing::warn!(id, error = %e, "import job could not be read"),
        };
        let cancel = d.cancels.signal(id);
        let outcome = self.run(&mut job, &cancel).await;
        job.status = match outcome {
            Err(e) => {
                job.progress.fail(e.to_string());
                JobStatus::Failed
            }
            Ok(()) if cancel.is_cancelled() => JobStatus::Cancelled,
            Ok(()) => JobStatus::Done,
        };
        job.progress.current = None;
        job.finished_at = Some(d.clock.now());
        if let Err(e) = d.store.save(&job).await {
            tracing::warn!(id, error = %e, "import job result not saved");
        }
        d.hub.publish(&job);
        d.hub.finish(id);
        d.cancels.remove(id);
    }

    /// Stops tracking a queued job that will not run before shutdown, so its
    /// open progress streams end and never hold up the server's shutdown.
    /// The stored job stays queued; the next start marks it failed.
    pub fn abandon(&self, id: ImportJobId) {
        self.deps.hub.finish(id);
        self.deps.cancels.remove(id);
    }

    async fn run(&self, job: &mut ImportJob, cancel: &CancelSignal) -> Result<(), DomainError> {
        let d = &self.deps;
        if cancel.is_cancelled() {
            return Ok(());
        }
        job.status = JobStatus::Running;
        job.started_at = Some(d.clock.now());
        d.store.save(job).await?;
        d.hub.publish(job);

        let dates = job.request.organize == Organize::ByDate;
        let files = d.files.scan(&job.request.source, dates, cancel).await?;
        let ops = plan(&job.request, files);
        job.progress.files_total = ops.len() as u64;
        job.progress.bytes_total = ops.iter().map(|o| o.size).sum();
        for op in &ops {
            if cancel.is_cancelled() {
                break;
            }
            job.progress.current = Some(op.source.to_string());
            d.hub.publish(job);
            match transfer_one(d, job, op, cancel).await {
                Ok(Outcome::Copied(bytes)) => {
                    job.progress.files_done += 1;
                    job.progress.bytes_done += bytes;
                }
                Ok(Outcome::Duplicate) => {
                    job.progress.files_skipped += 1;
                    job.progress.bytes_done += op.size;
                }
                Ok(Outcome::Cancelled) => break,
                Err(e) => job.progress.fail(format!("{}: {e}", op.source)),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::imports::ImportJobStore;

    use super::*;
    use crate::imports::SubmitImport;
    use crate::imports::fakes::{Fx, request};

    async fn run(fx: &Fx) -> ImportJob {
        let job = SubmitImport::new(fx.deps()).execute(request()).await.unwrap();
        RunImport::new(fx.deps()).execute(job.id).await;
        fx.store.get(job.id).await.unwrap().unwrap()
    }

    #[tokio::test]
    async fn copies_skips_duplicates_and_renames_clashes() {
        let fx = Fx::default();
        fx.files.add_source("Volumes/Card/a.jpg", 10);
        fx.files.add_source("Volumes/Card/b.jpg", 20);
        fx.files.add_source("Volumes/Card/c.jpg", 30);
        fx.files.add_source("Volumes/Card/notes.txt", 5);
        fx.files.add_target("Photos/a.jpg", 10, true); // same content: skipped
        fx.files.add_target("Photos/b.jpg", 99, false); // other file: renamed
        let job = run(&fx).await;
        assert_eq!(job.status, JobStatus::Done);
        assert_eq!(
            (
                job.progress.files_total,
                job.progress.files_done,
                job.progress.files_skipped
            ),
            (3, 2, 1)
        );
        assert_eq!(job.progress.bytes_done, job.progress.bytes_total);
        assert_eq!(fx.files.written(), ["Photos/b (2).jpg", "Photos/c.jpg"]);
        assert!(fx.hub.is_finished(job.id));
    }

    #[tokio::test]
    async fn failed_files_are_recorded_and_the_job_goes_on() {
        let fx = Fx::default();
        fx.files.add_source("Volumes/Card/bad.jpg", 1);
        fx.files.add_source("Volumes/Card/good.jpg", 1);
        let job = run(&fx).await;
        assert_eq!(job.status, JobStatus::Done);
        assert_eq!(job.progress.files_failed, 1);
        assert!(job.progress.errors[0].starts_with("Volumes/Card/bad.jpg: "));
        assert_eq!(fx.files.written(), ["Photos/good.jpg"]);
    }

    #[tokio::test]
    async fn cancel_midway_stops_before_the_next_file() {
        let fx = Fx::default();
        for name in ["a", "b", "c"] {
            fx.files.add_source(&format!("Volumes/Card/{name}.jpg"), 1);
        }
        fx.files.cancel_during("Volumes/Card/b.jpg");
        let job = run(&fx).await;
        assert_eq!(job.status, JobStatus::Cancelled);
        assert_eq!(fx.files.written(), ["Photos/a.jpg"]);
        assert_eq!(job.progress.files_done, 1);
    }

    #[tokio::test]
    async fn a_failing_scan_fails_the_job() {
        let fx = Fx::default();
        fx.files.fail_scan();
        let job = run(&fx).await;
        assert_eq!(job.status, JobStatus::Failed);
        assert_eq!(job.progress.errors.len(), 1);
    }
}
