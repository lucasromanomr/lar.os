//! Use case: stop publishing an app.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::{ExposureListeners, ExposureStore, TailscaleClient, TailscaleState};

/// Use case: remove the Tailscale entry, close the listener and forget the
/// exposure. With Tailscale gone or its service down, there is nothing to
/// remove there and the rest still happens.
#[derive(Clone)]
pub struct DeleteExposure {
    store: Arc<dyn ExposureStore>,
    client: Arc<dyn TailscaleClient>,
    listeners: Arc<dyn ExposureListeners>,
}

impl std::fmt::Debug for DeleteExposure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeleteExposure").finish_non_exhaustive()
    }
}

impl DeleteExposure {
    pub fn new(
        store: Arc<dyn ExposureStore>,
        client: Arc<dyn TailscaleClient>,
        listeners: Arc<dyn ExposureListeners>,
    ) -> Self {
        Self {
            store,
            client,
            listeners,
        }
    }

    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        let exposure = self
            .store
            .list()
            .await?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| DomainError::NotFound("exposure".into()))?;
        let reachable = !matches!(
            self.client.status().await?.state,
            TailscaleState::NotInstalled | TailscaleState::MissingTun | TailscaleState::ServiceDown
        );
        if reachable {
            self.client.unserve(exposure.port.get()).await?;
        }
        self.listeners.close(exposure.internal_port);
        self.store.delete(id).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::{ExposureMode, ExposurePort};

    use super::super::fake::{FakeClient, FakeExposures, FakeListeners};
    use super::*;

    #[tokio::test]
    async fn removes_everywhere_even_with_the_service_down() {
        for (state, unserved) in [
            (TailscaleState::Running, true),
            (TailscaleState::ServiceDown, false),
        ] {
            let client = FakeClient::new(state);
            let store = Arc::new(FakeExposures::default());
            let listeners = Arc::new(FakeListeners::default());
            let port = ExposurePort::new(8443, ExposureMode::Tailnet).unwrap();
            let e = store
                .insert(1, ExposureMode::Tailnet, port, 41_001)
                .await
                .unwrap();
            listeners.open.lock().unwrap().push((1, 41_001));
            let delete = DeleteExposure::new(store.clone(), Arc::new(client.clone()), listeners.clone());
            delete.execute(e.id).await.unwrap();
            assert_eq!(client.calls() == ["unserve 8443"], unserved, "{state:?}");
            assert!(listeners.open.lock().unwrap().is_empty());
            assert!(store.list().await.unwrap().is_empty());
            assert!(matches!(
                delete.execute(e.id).await,
                Err(DomainError::NotFound(_))
            ));
        }
    }
}
