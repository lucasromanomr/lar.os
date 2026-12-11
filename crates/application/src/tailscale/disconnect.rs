//! Use case: turn Tailscale off ("Turn off" in Settings), staying signed in.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::ssh::SshService;
use lar_domain::tailscale::TailscaleClient;

/// Use case: `tailscale down`. The node stays signed in and the client keeps
/// it off across reboots; published apps stop answering (their serve entries
/// stay, so they come back with Tailscale). LarOS's kept options and key are
/// untouched, so turning it back on is one tap. Refused while SSH only takes
/// sign-ins over the tailnet.
#[derive(Clone)]
pub struct DisconnectTailscale {
    client: Arc<dyn TailscaleClient>,
    ssh: Arc<dyn SshService>,
}

impl std::fmt::Debug for DisconnectTailscale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisconnectTailscale").finish_non_exhaustive()
    }
}

impl DisconnectTailscale {
    pub fn new(client: Arc<dyn TailscaleClient>, ssh: Arc<dyn SshService>) -> Self {
        Self { client, ssh }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        super::require_service(self.client.as_ref()).await?;
        super::refuse_if_ssh_needs_tailnet(self.ssh.as_ref()).await?;
        self.client.down().await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::TailscaleState;

    use super::super::fake::FakeClient;
    use super::*;
    use crate::ssh::fakes::FakeSsh;

    #[tokio::test]
    async fn refuses_while_ssh_only_takes_the_tailnet() {
        let fake = FakeClient::new(TailscaleState::Running);
        let ssh = Arc::new(FakeSsh::installed());
        {
            let mut s = ssh.status.lock().unwrap();
            s.running = true;
            s.tailnet_only = true;
        }
        let down = DisconnectTailscale::new(Arc::new(fake.clone()), ssh.clone());
        let e = down.execute().await.unwrap_err();
        assert_eq!(e.code(), Some("tailscale_needed_by_ssh"));
        assert!(fake.calls().is_empty());

        ssh.status.lock().unwrap().tailnet_only = false;
        down.execute().await.unwrap();
        assert_eq!(fake.calls(), ["down"]);
    }
}
