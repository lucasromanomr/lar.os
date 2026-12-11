//! Background usage history: one averaged point a minute until shutdown.

use std::time::Duration;

use lar_application::system::RecordHistory;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

/// One minute: a week is 10 080 small rows, and the probes average over the whole minute.
pub const EVERY: Duration = Duration::from_secs(60);

/// Records a point every `every` (the first tick only primes the probes' previous reading,
/// so the first stored point is a real one-minute average). Stops when `cancel` fires.
pub fn spawn(record: RecordHistory, every: Duration, cancel: CancellationToken) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(every);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut failing = false;
        let mut primed = false;
        loop {
            tokio::select! {
                () = cancel.cancelled() => break,
                _ = ticks.tick() => {}
            }
            if !primed {
                primed = record.prime().await.is_ok();
                continue;
            }
            // Not raced against `cancel`: a point is a few file reads and one insert.
            match record.execute().await {
                Ok(_) if failing => {
                    tracing::info!("usage history is recording again");
                    failing = false;
                }
                Ok(_) => {}
                Err(e) if !failing => {
                    tracing::warn!(error = %e, "recording usage history failed");
                    failing = true;
                }
                Err(_) => {}
            }
        }
        tracing::debug!("history recorder stopped");
    })
}
