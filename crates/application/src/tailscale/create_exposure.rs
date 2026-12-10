//! Use case: publish a gateway route on the tailnet or through Funnel.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::gateway::{RouteId, RouteRepository};
use lar_domain::tailscale::{
    Exposure, ExposureListeners, ExposureMode, ExposurePort, ExposureStore, TailscaleClient, TailscaleState,
};

use super::ExposureLock;

/// What the owner asked to publish.
#[derive(Debug, Clone, Copy)]
pub struct ExposureRequest {
    pub route_id: RouteId,
    pub mode: ExposureMode,
    pub port: u16,
    /// Funnel puts the app on the internet: the owner must say so explicitly.
    pub confirm_funnel: bool,
}

/// Use case: open a loopback listener for the route (gate included), point
/// Tailscale at it and remember the exposure. Undoes the earlier steps when a
/// later one fails.
#[derive(Clone)]
pub struct CreateExposure {
    store: Arc<dyn ExposureStore>,
    client: Arc<dyn TailscaleClient>,
    listeners: Arc<dyn ExposureListeners>,
    routes: Arc<dyn RouteRepository>,
    lock: ExposureLock,
}

impl std::fmt::Debug for CreateExposure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateExposure").finish_non_exhaustive()
    }
}

impl CreateExposure {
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

    pub async fn execute(&self, req: ExposureRequest) -> Result<Exposure, DomainError> {
        let port = ExposurePort::new(req.port, req.mode)?;
        if req.mode == ExposureMode::Funnel && !req.confirm_funnel {
            return Err(DomainError::Invalid(
                "confirm that the app goes on the internet".into(),
            ));
        }
        if !self.routes.list().await?.iter().any(|r| r.id == req.route_id) {
            return Err(DomainError::NotFound("route".into()));
        }
        if self.client.status().await?.state != TailscaleState::Running {
            return Err(DomainError::Invalid("connect Tailscale first".into()));
        }
        let _turn = self.lock.acquire().await;
        if self.store.list().await?.iter().any(|e| e.port == port) {
            return Err(DomainError::Conflict("that port already publishes an app".into()));
        }
        // Serving a port replaces whatever Tailscale had there, set up by
        // LarOS or by hand: a port in use anywhere is taken.
        if self.client.ports_in_use().await?.contains(&port.get()) {
            return Err(DomainError::Conflict(
                "Tailscale already serves something on that port".into(),
            ));
        }

        let internal = self.listeners.open(req.route_id, None).await?;
        let exposure = match self.store.insert(req.route_id, req.mode, port, internal).await {
            Ok(e) => e,
            Err(e) => {
                self.listeners.close(internal);
                return Err(e);
            }
        };
        if let Err(e) = self.client.serve(&exposure.served()).await {
            let _ = self.store.delete(exposure.id).await;
            self.listeners.close(internal);
            return Err(e);
        }
        Ok(exposure)
    }
}

#[cfg(test)]
mod tests {
    use crate::gateway::fake::{FakeRoutes, new_route};

    use super::super::fake::{FakeClient, FakeExposures, FakeListeners};
    use super::*;

    struct World {
        client: FakeClient,
        store: Arc<FakeExposures>,
        listeners: Arc<FakeListeners>,
        create: CreateExposure,
        route: RouteId,
    }

    async fn world(state: TailscaleState) -> World {
        let client = FakeClient::new(state);
        let store = Arc::new(FakeExposures::default());
        let listeners = Arc::new(FakeListeners::default());
        let routes = Arc::new(FakeRoutes::default());
        let route = routes
            .insert(new_route("jellyfin.home.example.com"))
            .await
            .unwrap()
            .id;
        let create = CreateExposure::new(
            store.clone(),
            Arc::new(client.clone()),
            listeners.clone(),
            routes,
            ExposureLock::default(),
        );
        World {
            client,
            store,
            listeners,
            create,
            route,
        }
    }

    fn request(route_id: RouteId, mode: ExposureMode, port: u16, confirm_funnel: bool) -> ExposureRequest {
        ExposureRequest {
            route_id,
            mode,
            port,
            confirm_funnel,
        }
    }

    #[tokio::test]
    async fn publishes_through_a_loopback_listener() {
        let w = world(TailscaleState::Running).await;
        let e = w
            .create
            .execute(request(w.route, ExposureMode::Tailnet, 8443, false))
            .await
            .unwrap();
        assert_eq!(e.internal_port, 41_001);
        assert_eq!(w.client.calls(), ["serve 8443->41001 funnel=false"]);
        assert_eq!(*w.listeners.open.lock().unwrap(), [(w.route, 41_001)]);

        let again = w
            .create
            .execute(request(w.route, ExposureMode::Tailnet, 8443, false))
            .await;
        assert!(matches!(again, Err(DomainError::Conflict(_))));
    }

    #[tokio::test]
    async fn a_port_tailscale_serves_for_someone_else_is_taken() {
        let w = world(TailscaleState::Running).await;
        w.client.foreign.lock().unwrap().push(8443);
        let r = w
            .create
            .execute(request(w.route, ExposureMode::Tailnet, 8443, false))
            .await;
        assert!(matches!(r, Err(DomainError::Conflict(_))));
        assert!(w.client.calls().is_empty(), "nothing was replaced");
        assert!(w.listeners.open.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn funnel_needs_confirmation_and_an_allowed_port() {
        let w = world(TailscaleState::Running).await;
        for (port, confirm) in [(10000, false), (9000, true)] {
            let r = w
                .create
                .execute(request(w.route, ExposureMode::Funnel, port, confirm))
                .await;
            assert!(matches!(r, Err(DomainError::Invalid(_))), "{port} {confirm}");
        }
        w.create
            .execute(request(w.route, ExposureMode::Funnel, 10000, true))
            .await
            .unwrap();
        assert_eq!(w.client.calls(), ["serve 10000->41001 funnel=true"]);
    }

    #[tokio::test]
    async fn refuses_unknown_routes_and_a_disconnected_tailnet() {
        let w = world(TailscaleState::Running).await;
        let r = w
            .create
            .execute(request(999, ExposureMode::Tailnet, 8443, false))
            .await;
        assert!(matches!(r, Err(DomainError::NotFound(_))));

        let w = world(TailscaleState::Stopped).await;
        let r = w
            .create
            .execute(request(w.route, ExposureMode::Tailnet, 8443, false))
            .await;
        assert!(matches!(r, Err(DomainError::Invalid(_))));
        assert!(w.listeners.open.lock().unwrap().is_empty());
        assert!(w.store.list().await.unwrap().is_empty());
    }
}
