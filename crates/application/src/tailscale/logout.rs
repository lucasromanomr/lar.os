//! Use case: sign the server out of the tailnet.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::ssh::SshService;
use lar_domain::tailscale::TailscaleClient;

/// Use case: sign the server out of the tailnet.
#[derive(Clone)]
pub struct LogoutTailscale {
    client: Arc<dyn TailscaleClient>,
    ssh: Arc<dyn SshService>,
}

impl std::fmt::Debug for LogoutTailscale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LogoutTailscale").finish_non_exhaustive()
    }
}

impl LogoutTailscale {
    pub fn new(client: Arc<dyn TailscaleClient>, ssh: Arc<dyn SshService>) -> Self {
        Self { client, ssh }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        super::require_service(self.client.as_ref()).await?;
        super::refuse_if_ssh_needs_tailnet(self.ssh.as_ref()).await?;
        self.client.logout().await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::TailscaleState;

    use super::super::fake::FakeClient;
    use super::*;
    use crate::ssh::fakes::FakeSsh;

    #[tokio::test]
    async fn needs_a_running_service() {
        let down = FakeClient::new(TailscaleState::ServiceDown);
        let e = LogoutTailscale::new(Arc::new(down.clone()), Arc::new(FakeSsh::default()))
            .execute()
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::Unavailable(_)));
        assert!(down.calls().is_empty());

        let up = FakeClient::new(TailscaleState::Running);
        LogoutTailscale::new(Arc::new(up.clone()), Arc::new(FakeSsh::default()))
            .execute()
            .await
            .unwrap();
        assert_eq!(up.calls(), ["logout"]);
    }
}
