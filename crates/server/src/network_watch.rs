//! Background task: keeps the saved primary link in force, since it lives only
//! in NetworkManager's running connections.

use std::time::Duration;

use lar_application::network::ReapplyPrimaryLink;
use lar_infrastructure::network::{DeviceActivations, NmBus};
use tokio_util::sync::CancellationToken;

/// Wait after an activation before re-applying, so a burst (both links coming up
/// after boot, a NetworkManager rollback) is handled once, after DHCP settles.
const SETTLE: Duration = Duration::from_secs(2);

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
    run_once(&reapply).await;
    loop {
        tokio::select! {
            () = cancel.cancelled() => return,
            seen = activations.next() => if seen.is_none() {
                tracing::warn!("network: NetworkManager signal stream ended");
                return;
            },
        }
        tokio::select! {
            () = cancel.cancelled() => return,
            () = tokio::time::sleep(SETTLE) => {}
        }
        run_once(&reapply).await;
    }
}

async fn run_once(reapply: &ReapplyPrimaryLink) {
    match reapply.execute().await {
        Ok(true) => tracing::info!("network: primary link re-applied"),
        Ok(false) => {}
        Err(e) => tracing::warn!(error = %e, "network: could not re-apply the primary link"),
    }
}
