//! Background task: keeps the saved primary link in force, since it lives only
//! in NetworkManager's running connections.

use std::time::Duration;

use lar_application::network::{Reapplied, ReapplyPrimaryLink};
use lar_infrastructure::network::{DeviceActivations, NmBus};
use tokio_util::sync::CancellationToken;

/// Wait after an activation before re-applying, so a burst (both links coming up
/// after boot, a NetworkManager rollback) is handled once, after DHCP settles.
const SETTLE: Duration = Duration::from_secs(2);
/// How often to try again while a change waits for confirmation, so a link that
/// came up meanwhile still gets the saved choice once the change ends.
const BUSY_RETRY: Duration = Duration::from_secs(5);

pub async fn keep_primary_link(reapply: ReapplyPrimaryLink, bus: NmBus, cancel: CancellationToken) {
    let mut activations = match DeviceActivations::subscribe(&bus, cancel.clone()).await {
        Ok(a) => a,
        Err(e) => {
            // Machines without NetworkManager (or without a system bus) still run LarOS.
            tracing::info!(error = %e, "network: not watching NetworkManager");
            return;
        }
    };
    // Subscribed first, so an activation during this first pass is not missed.
    let mut busy = run_once(&reapply).await;
    loop {
        let retry = async {
            if busy {
                tokio::time::sleep(BUSY_RETRY).await;
            } else {
                std::future::pending::<()>().await;
            }
        };
        tokio::select! {
            () = cancel.cancelled() => return,
            seen = activations.next() => if seen.is_none() {
                tracing::warn!("network: NetworkManager signal stream ended");
                return;
            },
            () = retry => {}
        }
        tokio::select! {
            () = cancel.cancelled() => return,
            () = tokio::time::sleep(SETTLE) => {}
        }
        busy = run_once(&reapply).await;
    }
}

/// True when skipped because a change was running or pending: try again later.
async fn run_once(reapply: &ReapplyPrimaryLink) -> bool {
    match reapply.execute().await {
        Ok(Reapplied::Applied) => tracing::info!("network: primary link re-applied"),
        Ok(Reapplied::NothingSaved) => {}
        Ok(Reapplied::Busy) => return true,
        Err(e) => tracing::warn!(error = %e, "network: could not re-apply the primary link"),
    }
    false
}
