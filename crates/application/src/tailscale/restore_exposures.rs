//! Use case: bring every exposure back after LarOS starts.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::gateway::RouteRepository;
use lar_domain::tailscale::{
    Exposure, ExposureListeners, ExposureStore, ServedPort, TailscaleClient, TailscaleState,
};

use super::ExposureLock;

/// Use case: run once at startup. Reopens each loopback listener (on its old
/// port when free), removes exposures whose route was deleted, and re-serves
/// only what Tailscale is missing, so nothing is duplicated. With Tailscale
/// not running the listeners still open; serving waits for the next start.
///
/// One exposure failing never stops the others; the failures are reported
/// together at the end. An exposure whose route is gone is forgotten only once
/// Tailscale confirmed its entry is gone, so a later start can retry.
#[derive(Clone)]
pub struct RestoreExposures {
    store: Arc<dyn ExposureStore>,
    client: Arc<dyn TailscaleClient>,
    listeners: Arc<dyn ExposureListeners>,
    routes: Arc<dyn RouteRepository>,
    lock: ExposureLock,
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
        lock: ExposureLock,
    ) -> Self {
        Self {
            store,
            client,
            listeners,
            routes,
            lock,
        }
    }

    /// How many entries were handed to Tailscale again.
    pub async fn execute(&self) -> Result<usize, DomainError> {
        let _turn = self.lock.acquire().await;
        let routes = self.routes.list().await?;
        let running = self.client.status().await?.state == TailscaleState::Running;
        let served = if running {
            self.client.served().await?
        } else {
            Vec::new()
        };
        let mut reserved = 0;
        let mut failures = Vec::new();
        for exposure in self.store.list().await? {
            let port = exposure.port.get();
            let outcome = if routes.iter().any(|r| r.id == exposure.route_id) {
                self.restore(exposure, running, &served).await
            } else {
                self.drop_orphan(&exposure, running).await.map(|()| false)
            };
            match outcome {
                Ok(true) => reserved += 1,
                Ok(false) => {}
                Err(e) => failures.push(format!("port {port}: {e}")),
            }
        }
        if failures.is_empty() {
            Ok(reserved)
        } else {
            Err(DomainError::external("tailscale exposures", failures.join("; ")))
        }
    }

    /// Reopens the listener and serves the entry when Tailscale lacks it.
    /// `true` when it was handed to Tailscale again.
    async fn restore(
        &self,
        mut exposure: Exposure,
        running: bool,
        served: &[ServedPort],
    ) -> Result<bool, DomainError> {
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
            return Ok(true);
        }
        Ok(false)
    }

    /// The app's route is gone: so is its exposure, once Tailscale no longer
    /// serves it. Not installed means there is nothing left to remove.
    async fn drop_orphan(&self, exposure: &Exposure, running: bool) -> Result<(), DomainError> {
        if running {
            self.client.unserve(exposure.port.get()).await?;
        } else if self.client.status().await?.state != TailscaleState::NotInstalled {
            // Kept for the next start: Tailscale still holds the entry.
            return Ok(());
        }
        self.store.delete(exposure.id).await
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

        let restore = RestoreExposures::new(
            store.clone(),
            Arc::new(client.clone()),
            listeners.clone(),
            routes,
            ExposureLock::default(),
        );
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

    #[tokio::test]
    async fn one_failure_does_not_stop_the_others() {
        let client = FakeClient::new(TailscaleState::Running);
        let store = Arc::new(FakeExposures::default());
        let routes = Arc::new(FakeRoutes::default());
        let app = routes.insert(new_route("app.home.example.com")).await.unwrap().id;
        let funnel = ExposurePort::new(10000, ExposureMode::Funnel).unwrap();
        let tailnet = ExposurePort::new(9443, ExposureMode::Tailnet).unwrap();
        store
            .insert(app, ExposureMode::Funnel, funnel, 41_500)
            .await
            .unwrap();
        store
            .insert(app, ExposureMode::Tailnet, tailnet, 41_600)
            .await
            .unwrap();
        client.serve_fails.lock().unwrap().push(10000);

        let restore = RestoreExposures::new(
            store.clone(),
            Arc::new(client.clone()),
            Arc::new(FakeListeners::default()),
            routes,
            ExposureLock::default(),
        );
        let r = restore.execute().await;
        assert!(matches!(r, Err(DomainError::External { .. })), "{r:?}");
        assert_eq!(
            client.calls(),
            ["serve 10000->41500 funnel=true", "serve 9443->41600 funnel=false"]
        );
    }

    #[tokio::test]
    async fn an_orphan_stays_until_tailscale_lets_go_of_it() {
        let store = Arc::new(FakeExposures::default());
        let port = ExposurePort::new(8443, ExposureMode::Funnel).unwrap();
        store.insert(7, ExposureMode::Funnel, port, 41_500).await.unwrap();
        let restore = |client: &FakeClient| {
            RestoreExposures::new(
                store.clone(),
                Arc::new(client.clone()),
                Arc::new(FakeListeners::default()),
                Arc::new(FakeRoutes::default()),
                ExposureLock::default(),
            )
        };

        let down = FakeClient::new(TailscaleState::ServiceDown);
        restore(&down).execute().await.unwrap();
        assert_eq!(store.list().await.unwrap().len(), 1, "service down");

        let failing = FakeClient::new(TailscaleState::Running);
        *failing.unserve_fails.lock().unwrap() = true;
        assert!(restore(&failing).execute().await.is_err());
        assert_eq!(store.list().await.unwrap().len(), 1, "unserve failed");

        let running = FakeClient::new(TailscaleState::Running);
        restore(&running).execute().await.unwrap();
        assert!(store.list().await.unwrap().is_empty());
    }
}
