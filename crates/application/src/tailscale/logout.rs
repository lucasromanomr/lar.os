//! Use case: sign the server out of the tailnet.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::TailscaleClient;

/// Use case: sign the server out of the tailnet.
#[derive(Clone)]
pub struct LogoutTailscale {
    client: Arc<dyn TailscaleClient>,
}

impl std::fmt::Debug for LogoutTailscale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LogoutTailscale").finish_non_exhaustive()
    }
}

impl LogoutTailscale {
    pub fn new(client: Arc<dyn TailscaleClient>) -> Self {
        Self { client }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        super::require_service(self.client.as_ref()).await?;
        self.client.logout().await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::TailscaleState;

    use super::super::fake::FakeClient;
    use super::*;

    #[tokio::test]
    async fn needs_a_running_service() {
        let down = FakeClient::new(TailscaleState::ServiceDown);
        let e = LogoutTailscale::new(Arc::new(down.clone()))
            .execute()
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::Unavailable(_)));
        assert!(down.calls().is_empty());

        let up = FakeClient::new(TailscaleState::Running);
        LogoutTailscale::new(Arc::new(up.clone()))
            .execute()
            .await
            .unwrap();
        assert_eq!(up.calls(), ["logout"]);
    }
}
