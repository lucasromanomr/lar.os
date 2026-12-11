//! Composition of the UPS feature: NUT adapters, the use cases and the watch loop.

use std::sync::Arc;
use std::time::Duration;

use lar_api::ups::UpsState;
use lar_application::power::RequestPowerAction;
use lar_application::ups::{CheckUps, GetUps, SetUpUps, UpdateUpsSettings, UpsDeps};
use lar_domain::notifications::Notifier;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::ups::{NutMonitor, NutSetup, SqliteUpsSettings};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// Between two looks at the UPS: short, so a power cut is noticed and acted on quickly.
const EVERY: Duration = Duration::from_secs(10);

/// The feature's state and its watch loop. Trial mode never powers the host off, so the loop
/// does not run there.
pub fn build(
    db: SqlitePool,
    notifier: Arc<dyn Notifier>,
    power: RequestPowerAction,
    trial: bool,
    cancel: CancellationToken,
) -> (UpsState, JoinHandle<()>) {
    let deps = UpsDeps {
        monitor: Arc::new(NutMonitor::default()),
        setup: Arc::new(NutSetup::default()),
        settings: Arc::new(SqliteUpsSettings::new(db)),
        notifier,
    };
    let state = UpsState {
        get: GetUps::new(deps.clone()),
        update: UpdateUpsSettings::new(deps.clone()),
        set_up: SetUpUps::new(deps.clone()),
    };
    let check = CheckUps::new(deps, power);
    let watch = if trial {
        tokio::spawn(async {})
    } else {
        spawn(check, cancel)
    };
    (state, watch)
}

fn spawn(check: CheckUps, cancel: CancellationToken) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut last_error: Option<String> = None;
        loop {
            tokio::select! {
                () = cancel.cancelled() => break,
                () = tokio::time::sleep(EVERY) => {}
            }
            match check.execute().await {
                Ok(()) => last_error = None,
                Err(e) => {
                    let text = e.to_string();
                    if last_error.as_deref() != Some(text.as_str()) {
                        tracing::warn!(error = %text, "UPS check failed");
                    }
                    last_error = Some(text);
                }
            }
        }
    })
}
