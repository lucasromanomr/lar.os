//! Use case: the published apps and whether Tailscale serves them right now.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::{Exposure, ExposureStore, TailscaleClient, TailscaleState};

/// An exposure plus whether Tailscale is serving it at this moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExposureView {
    pub exposure: Exposure,
    /// `false` while Tailscale is down or its serve config lost the entry.
    pub active: bool,
}

/// Use case: list exposures with their live state.
#[derive(Clone)]
pub struct ListExposures {
    store: Arc<dyn ExposureStore>,
    client: Arc<dyn TailscaleClient>,
}

impl std::fmt::Debug for ListExposures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListExposures").finish_non_exhaustive()
    }
}

impl ListExposures {
    pub fn new(store: Arc<dyn ExposureStore>, client: Arc<dyn TailscaleClient>) -> Self {
        Self { store, client }
    }

    pub async fn execute(&self) -> Result<Vec<ExposureView>, DomainError> {
        // Tailscale down or missing: everything shows as inactive, nothing is lost.
        // The serve config outlives `tailscale down`, so it alone proves nothing.
        let running = matches!(self.client.status().await, Ok(s) if s.state == TailscaleState::Running);
        let served = if running {
            self.client.served().await.unwrap_or_default()
        } else {
            Vec::new()
        };
        Ok(self
            .store
            .list()
            .await?
            .into_iter()
            .map(|exposure| ExposureView {
                active: served.contains(&exposure.served()),
                exposure,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::{ExposureMode, ExposurePort};

    use super::super::fake::{FakeClient, FakeExposures};
    use super::*;

    #[tokio::test]
    async fn active_only_while_tailscale_runs() {
        let store = Arc::new(FakeExposures::default());
        let port = ExposurePort::new(8443, ExposureMode::Tailnet).unwrap();
        let e = store
            .insert(1, ExposureMode::Tailnet, port, 41_001)
            .await
            .unwrap();
        for (state, active) in [(TailscaleState::Running, true), (TailscaleState::Stopped, false)] {
            let client = FakeClient::new(state);
            client.served.lock().unwrap().push(e.served());
            let list = ListExposures::new(store.clone(), Arc::new(client));
            assert_eq!(list.execute().await.unwrap()[0].active, active, "{state:?}");
        }
    }
}
