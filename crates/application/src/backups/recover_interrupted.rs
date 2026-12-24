//! Use case: tidy up after a run the last stop of LarOS cut short.

use super::BackupDeps;
use super::copy_items::start_after_copy;

/// Use case: at boot, close unfinished runs and start the apps their copies had stopped.
///
/// An app stopped for a *restore* is not started: its data may be half replaced.
#[derive(Debug, Clone)]
pub struct RecoverInterrupted {
    deps: BackupDeps,
}

impl RecoverInterrupted {
    /// Builds the use case from the feature's ports.
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    /// Failures are logged: they must not keep the server from starting.
    pub async fn execute(&self) {
        let deps = &self.deps;
        if let Err(e) = deps.runs.interrupt_unfinished(deps.clock.now()).await {
            tracing::warn!(error = %e, "backups: could not close unfinished runs");
        }
        let apps = match deps.runs.stopped_apps().await {
            Ok(apps) => apps,
            Err(e) => {
                tracing::warn!(error = %e, "backups: could not read the apps stopped for a copy");
                return;
            }
        };
        for id in apps {
            match deps.apps.get(&id).await {
                Ok(Some(_)) => {
                    tracing::info!(app = %id, "backups: starting the app an interrupted copy had stopped");
                    start_after_copy(deps, &id).await;
                }
                Ok(None) => {
                    let _ = deps.runs.forget_stopped(&id).await;
                }
                Err(e) => tracing::warn!(error = %e, app = %id, "backups: could not look the app up"),
            }
        }
    }
}
