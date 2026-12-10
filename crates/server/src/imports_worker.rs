//! The single import worker: takes job ids from the queue and runs them one at
//! a time, so two imports never fight over the same disks.

use lar_application::imports::{ImportCancels, RunImport};
use lar_domain::imports::ImportJobId;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// Jobs that may wait in the queue; more are refused with `409`.
pub const QUEUE_CAPACITY: usize = 32;

/// Runs queued jobs until `stop` fires. At shutdown the running job is asked to
/// stop and awaited, so it removes its temporary file and saves its state
/// (cancelled); jobs still queued stop being tracked, which ends their progress
/// streams, and are marked failed at the next start.
pub fn spawn(
    mut jobs: mpsc::Receiver<ImportJobId>,
    run: RunImport,
    cancels: ImportCancels,
    stop: CancellationToken,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            // `recv` is cancel-safe: an id is never lost to the other branch.
            let id = tokio::select! {
                () = stop.cancelled() => break,
                id = jobs.recv() => match id {
                    Some(id) => id,
                    None => break,
                },
            };
            let job = run.execute(id);
            tokio::pin!(job);
            tokio::select! {
                () = &mut job => {}
                () = stop.cancelled() => {
                    cancels.cancel_all();
                    job.await;
                    break;
                }
            }
        }
        // No more ids are taken; the ones waiting would keep SSE streams open.
        jobs.close();
        while let Ok(id) = jobs.try_recv() {
            run.abandon(id);
        }
        tracing::debug!("import worker stopped");
    })
}

#[cfg(test)]
mod tests;
