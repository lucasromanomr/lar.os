//! Composition of dynamic DNS: the adapters, the use cases and the loop that keeps the name
//! pointing home.

use std::sync::Arc;
use std::time::Duration;

use lar_api::ddns::DdnsState;
use lar_application::ddns::{DdnsDeps, GetDdns, RemoveDdns, SaveDdns, SyncDdns};
use lar_domain::notifications::Notifier;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::SystemClock;
use lar_infrastructure::ddns::{HttpDdnsUpdater, HttpPublicIp, SqliteDdnsStore};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// First look after start, once the network is up.
const FIRST: Duration = Duration::from_secs(60);
/// Between two looks at the public address. Providers only hear from us on a change.
const EVERY: Duration = Duration::from_secs(5 * 60);

/// The feature's state and its loop.
pub fn build(
    db: SqlitePool,
    notifier: Arc<dyn Notifier>,
    cancel: CancellationToken,
) -> anyhow::Result<(DdnsState, JoinHandle<()>)> {
    let deps = DdnsDeps {
        store: Arc::new(SqliteDdnsStore::new(db)),
        public_ip: Arc::new(HttpPublicIp::new()?),
        updater: Arc::new(HttpDdnsUpdater::new()?),
        notifier,
        clock: Arc::new(SystemClock),
    };
    let sync = SyncDdns::new(deps.clone());
    let state = DdnsState {
        get: GetDdns::new(deps.clone()),
        save: SaveDdns::new(deps.clone()),
        remove: RemoveDdns::new(deps),
        sync: sync.clone(),
    };
    Ok((state, spawn(sync, cancel)))
}

fn spawn(sync: SyncDdns, cancel: CancellationToken) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut wait = FIRST;
        loop {
            tokio::select! {
                () = cancel.cancelled() => break,
                () = tokio::time::sleep(wait) => {}
            }
            // Failures are kept in the status and reported once by the use case.
            if let Err(e) = sync.execute(false).await {
                tracing::warn!(error = %e, "dynamic DNS check failed");
            }
            wait = EVERY;
        }
    })
}
