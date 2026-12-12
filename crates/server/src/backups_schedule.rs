//! Starts scheduled backups and monthly restore tests: one look a minute,
//! after a grace period at boot (a Raspberry Pi without an RTC battery can
//! start with a clock that is far off until NTP answers).

use std::time::Duration;

use lar_application::backups::{RunScheduled, Started};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// Time between two looks at the schedules.
const EVERY: Duration = Duration::from_secs(60);

/// Nothing starts this soon after LarOS starts.
pub const BOOT_GRACE: Duration = Duration::from_secs(10 * 60);

/// Starts the loop; it ends when `cancel` fires.
pub fn spawn(scheduled: RunScheduled, grace: Duration, cancel: CancellationToken) -> JoinHandle<()> {
    tokio::spawn(async move {
        tokio::select! {
            () = cancel.cancelled() => return,
            () = tokio::time::sleep(grace) => {}
        }
        // The last error, so a lasting problem (restic missing) is logged once.
        let mut last_error: Option<String> = None;
        loop {
            match scheduled.execute().await {
                Ok(Some(Started::Backup(plan))) => tracing::info!(plan = plan.0, "scheduled backup started"),
                Ok(Some(Started::RestoreTest(plan))) => tracing::info!(plan = plan.0, "restore test started"),
                Ok(Some(Started::Replica(plan))) => tracing::info!(plan = plan.0, "Drive backup resumed"),
                Ok(None) => last_error = None,
                Err(e) => {
                    let text = e.to_string();
                    if last_error.as_deref() != Some(text.as_str()) {
                        tracing::warn!(error = %text, "scheduled backup could not start");
                    }
                    last_error = Some(text);
                }
            }
            tokio::select! {
                () = cancel.cancelled() => break,
                () = tokio::time::sleep(EVERY) => {}
            }
        }
        tracing::debug!("backup schedule stopped");
    })
}
