//! Composition of the Docker space feature: its use cases over the apps
//! records, and the loop behind the weekly cleanup of unused images.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use lar_api::docker_space::DockerSpaceState;
use lar_application::apps::AppsRuntime;
use lar_application::docker_space::{
    CleanDockerSpace, CleanupLock, DockerSpaceDeps, GetAutoClean, GetDockerSpace, PreviewCleanup,
    RunAutoClean, SetAutoClean,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::apps::BollardEngine;
use lar_infrastructure::docker_space::SqliteAutoCleanStore;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// How often the loop asks whether the weekly cleanup is due.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// First check after start, once Docker and the apps are up.
const FIRST_CHECK: Duration = Duration::from_secs(10 * 60);

/// The feature's state and its background loop. In trial mode the loop is
/// not started: Docker is shared with the previous installation there.
pub fn build(
    rt: &AppsRuntime,
    db: SqlitePool,
    trial: bool,
    shutdown: CancellationToken,
) -> (DockerSpaceState, JoinHandle<()>) {
    let deps = DockerSpaceDeps {
        space: Arc::new(BollardEngine::connect()),
        apps: rt.repo.clone(),
        files: rt.files.clone(),
        settings: rt.settings.clone(),
        running: Arc::new(CleanupLock::default()),
    };
    let store = Arc::new(SqliteAutoCleanStore::new(db));
    let clean = CleanDockerSpace::new(deps.clone());
    let weekly = RunAutoClean::new(store.clone(), clean.clone());
    let task = if trial {
        tokio::spawn(async {})
    } else {
        tokio::spawn(clean_weekly(weekly, shutdown))
    };
    let state = DockerSpaceState {
        usage: GetDockerSpace::new(deps.clone()),
        preview: PreviewCleanup::new(deps),
        clean,
        get_auto: GetAutoClean::new(store.clone()),
        set_auto: SetAutoClean::new(store),
    };
    (state, task)
}

/// Asks every hour whether a week has passed since the last cleanup, so a
/// server that was off on the day catches up when it is back.
async fn clean_weekly(round: RunAutoClean, shutdown: CancellationToken) {
    let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + FIRST_CHECK, CHECK_EVERY);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = shutdown.cancelled() => return,
            _ = ticks.tick() => {}
        }
        tokio::select! {
            () = shutdown.cancelled() => return,
            result = round.execute(SystemTime::now()) => match result {
                Ok(Some(r)) => tracing::info!(
                    removed = r.removed.len(),
                    freed_bytes = r.freed,
                    "weekly docker cleanup done"
                ),
                Ok(None) => {}
                Err(e) => tracing::warn!(error = %e, "weekly docker cleanup failed; retrying in an hour"),
            },
        }
    }
}
