//! Use case: enable and start the tailscaled service.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::{TailscaleClient, TailscaleState};

/// Use case: enable and start the tailscaled service.
#[derive(Clone)]
pub struct StartTailscaleService {
    client: Arc<dyn TailscaleClient>,
}

impl std::fmt::Debug for StartTailscaleService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartTailscaleService").finish_non_exhaustive()
    }
}

impl StartTailscaleService {
    pub fn new(client: Arc<dyn TailscaleClient>) -> Self {
        Self { client }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        match self.client.status().await?.state {
            TailscaleState::NotInstalled => {
                return Err(DomainError::Invalid("Tailscale is not installed".into()));
            }
            TailscaleState::MissingTun => {
                return Err(DomainError::Invalid(
                    "this system has no /dev/net/tun, so Tailscale cannot run".into(),
                ));
            }
            _ => {}
        }
        self.client.start_service().await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::TailscaleState;

    use super::super::fake::FakeClient;
    use super::*;

    #[tokio::test]
    async fn needs_the_client_and_tun() {
        for (state, ok) in [
            (TailscaleState::ServiceDown, true),
            (TailscaleState::NotInstalled, false),
            (TailscaleState::MissingTun, false),
        ] {
            let fake = FakeClient::new(state);
            let result = StartTailscaleService::new(Arc::new(fake.clone())).execute().await;
            assert_eq!(result.is_ok(), ok, "{state:?}");
            assert_eq!(fake.calls().len(), usize::from(ok));
        }
    }
}
