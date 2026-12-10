//! Use case: the published apps and whether Tailscale serves them right now.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::{Exposure, ExposureStore, TailscaleClient};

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
        let served = self.client.served().await.unwrap_or_default();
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
