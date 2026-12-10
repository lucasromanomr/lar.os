//! Use case: bring every exposure back after LarOS starts.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::gateway::RouteRepository;
use lar_domain::tailscale::{ExposureListeners, ExposureStore, TailscaleClient, TailscaleState};

/// Use case: run once at startup. Reopens each loopback listener (on its old
/// port when free), drops exposures whose route was deleted, and re-serves
/// only what Tailscale is missing, so nothing is duplicated. With Tailscale
/// not running the listeners still open; serving waits for the next start.
#[derive(Clone)]
pub struct RestoreExposures {
    store: Arc<dyn ExposureStore>,
    client: Arc<dyn TailscaleClient>,
    listeners: Arc<dyn ExposureListeners>,
    routes: Arc<dyn RouteRepository>,
}

impl std::fmt::Debug for RestoreExposures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestoreExposures").finish_non_exhaustive()
    }
}

impl RestoreExposures {
    pub fn new(
        store: Arc<dyn ExposureStore>,
        client: Arc<dyn TailscaleClient>,
        listeners: Arc<dyn ExposureListeners>,
        routes: Arc<dyn RouteRepository>,
    ) -> Self {
        Self {
            store,
            client,
            listeners,
            routes,
        }
    }

    /// How many entries were handed to Tailscale again.
    pub async fn execute(&self) -> Result<usize, DomainError> {
        let routes = self.routes.list().await?;
        let running = self.client.status().await?.state == TailscaleState::Running;
        let served = if running {
            self.client.served().await?
        } else {
            Vec::new()
        };
        let mut reserved = 0;
        for mut exposure in self.store.list().await? {
            if !routes.iter().any(|r| r.id == exposure.route_id) {
                // The app's route is gone: so is its exposure.
                if running {
                    let _ = self.client.unserve(exposure.port.get()).await;
                }
                self.store.delete(exposure.id).await?;
                continue;
            }
            let port = self
                .listeners
                .open(exposure.route_id, Some(exposure.internal_port))
                .await?;
            if port != exposure.internal_port {
                self.store.set_internal_port(exposure.id, port).await?;
                exposure.internal_port = port;
            }
            if running && !served.contains(&exposure.served()) {
                self.client.serve(&exposure.served()).await?;
                reserved += 1;
            }
        }
        Ok(reserved)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::{ExposureMode, ExposurePort};

    use crate::gateway::fake::{FakeRoutes, new_route};

    use super::super::fake::{FakeClient, FakeExposures, FakeListeners};
    use super::*;

    #[tokio::test]
    async fn reopens_moves_and_reserves_only_what_is_missing() {
        let client = FakeClient::new(TailscaleState::Running);
        let store = Arc::new(FakeExposures::default());
        let listeners = Arc::new(FakeListeners::default());
        let routes = Arc::new(FakeRoutes::default());
        let app = routes.insert(new_route("app.home.example.com")).await.unwrap().id;
        let tailnet = |p| ExposurePort::new(p, ExposureMode::Tailnet).unwrap();
        let kept = store
            .insert(app, ExposureMode::Tailnet, tailnet(8443), 41_500)
            .await
            .unwrap();
        let moved = store
            .insert(app, ExposureMode::Tailnet, tailnet(9443), 41_600)
            .await
            .unwrap();
        store
            .insert(app + 1, ExposureMode::Tailnet, tailnet(9999), 41_700)
            .await
            .unwrap();
        client.served.lock().unwrap().push(kept.served());
        listeners.busy.lock().unwrap().push(41_600);

        let restore =
            RestoreExposures::new(store.clone(), Arc::new(client.clone()), listeners.clone(), routes);
        assert_eq!(restore.execute().await.unwrap(), 1);
        assert_eq!(client.calls(), ["serve 9443->41001 funnel=false", "unserve 9999"]);
        let left = store.list().await.unwrap();
        assert_eq!(left.len(), 2, "the orphan is gone");
        assert_eq!(
            left.iter().find(|e| e.id == moved.id).unwrap().internal_port,
            41_001
        );
        assert_eq!(
            restore.execute().await.unwrap(),
            0,
            "a second run changes nothing"
        );
    }
}
