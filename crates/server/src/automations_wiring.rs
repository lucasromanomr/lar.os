//! Automations: the routes' use cases and the once-a-minute check that runs what is due.

use std::sync::Arc;
use std::time::Duration;

use lar_api::apps::AppsState;
use lar_api::automations::AutomationsState;
use lar_application::automations::{
    AddAutomation, AppsBridge, CheckAutomations, ListAutomations, RemoveAutomation, RunAutomation, Runner,
    UpdateAutomation,
};
use lar_domain::notifications::Notifier;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::SystemClock;
use lar_infrastructure::automations::{LocalArchiver, SqliteAutomationStore};
use lar_infrastructure::power::DateOffset;
use lar_infrastructure::system::ProcfsMetricsProbe;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

/// A minute: daily times are minutes, and `Above` holds are counted in minutes.
const EVERY: Duration = Duration::from_secs(60);

/// Builds the feature from the apps feature's use cases and the notifier.
pub fn build(
    db: SqlitePool,
    apps: &AppsState,
    notifier: Arc<dyn Notifier>,
    files_root: &std::path::Path,
    data_dir: &std::path::Path,
) -> (AutomationsState, CheckAutomations) {
    let archive = Arc::new(LocalArchiver::new(db.clone(), files_root, data_dir));
    let store = Arc::new(SqliteAutomationStore::new(db));
    let bridge = Arc::new(AppsBridge::new(apps.list.clone(), apps.control.clone()));
    let clock = Arc::new(SystemClock);
    let runner = Runner::new(store.clone(), bridge.clone(), notifier, clock.clone()).with_archiver(archive);
    let check = CheckAutomations::new(
        store.clone(),
        runner.clone(),
        bridge.clone(),
        // Its own probe, so CPU is the average of the minute between checks.
        Arc::new(ProcfsMetricsProbe::default()),
        Arc::new(DateOffset::system()),
        clock,
    );
    let state = AutomationsState {
        list: ListAutomations::new(store.clone()),
        add: AddAutomation::new(store.clone(), bridge),
        update: UpdateAutomation::new(store.clone()),
        remove: RemoveAutomation::new(store.clone()),
        run: RunAutomation::new(store, runner),
    };
    (state, check)
}

/// Checks once a minute until `cancel` fires. A check is never cut short: an app action in
/// flight finishes, so its outcome is recorded.
pub fn spawn(check: CheckAutomations, cancel: CancellationToken) -> JoinHandle<()> {
    tokio::spawn(async move {
        let (routine, archive) = check.split_archives();
        tokio::join!(watch(routine, &cancel), watch(archive, &cancel));
        tracing::debug!("automations stopped");
    })
}

async fn watch(check: CheckAutomations, cancel: &CancellationToken) {
    let mut ticks = tokio::time::interval(EVERY);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = cancel.cancelled() => break,
            _ = ticks.tick() => {}
        }
        if let Err(e) = check.execute().await {
            tracing::warn!(error = %e, "automation check failed");
        }
    }
}
