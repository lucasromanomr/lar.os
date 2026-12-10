//! Use case: turn Tailscale on (sign in when needed) with the owner's options.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::{TailscaleClient, UpOptions};

/// Use case: bring the server onto the tailnet. With an auth key it signs in
/// directly; without one the sign-in link appears in the status.
#[derive(Clone)]
pub struct ConnectTailscale {
    client: Arc<dyn TailscaleClient>,
}

impl std::fmt::Debug for ConnectTailscale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectTailscale").finish_non_exhaustive()
    }
}

impl ConnectTailscale {
    pub fn new(client: Arc<dyn TailscaleClient>) -> Self {
        Self { client }
    }

    pub async fn execute(&self, options: &UpOptions) -> Result<(), DomainError> {
        super::require_service(self.client.as_ref()).await?;
        self.client.up(options).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::{AuthKey, TailscaleState};

    use super::super::fake::FakeClient;
    use super::*;

    #[tokio::test]
    async fn passes_the_options_through() {
        let fake = FakeClient::new(TailscaleState::NeedsLogin);
        let options = UpOptions {
            auth_key: Some(AuthKey::parse("tskey-auth-k123-ABCdef456").unwrap()),
            ssh: true,
            ..UpOptions::default()
        };
        ConnectTailscale::new(Arc::new(fake.clone()))
            .execute(&options)
            .await
            .unwrap();
        assert_eq!(fake.calls(), ["up ssh=true key=true"]);
    }

    #[tokio::test]
    async fn refuses_without_the_client() {
        let fake = FakeClient::new(TailscaleState::NotInstalled);
        let e = ConnectTailscale::new(Arc::new(fake.clone()))
            .execute(&UpOptions::default())
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::Invalid(_)));
        assert!(fake.calls().is_empty());
    }
}
