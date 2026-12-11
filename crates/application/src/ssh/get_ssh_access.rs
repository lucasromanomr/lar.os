use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::ssh::{SshService, SshStatus};

use super::tailnet_connected;
use crate::tailscale::GetTailscaleStatus;

/// What the SSH group shows: the server's state and whether the tailnet
/// restriction can be turned on now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SshAccess {
    pub status: SshStatus,
    pub tailnet_connected: bool,
}

/// Use case: read the SSH server's state.
#[derive(Clone)]
pub struct GetSshAccess {
    ssh: Arc<dyn SshService>,
    tailscale: GetTailscaleStatus,
}

impl std::fmt::Debug for GetSshAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetSshAccess").finish_non_exhaustive()
    }
}

impl GetSshAccess {
    pub fn new(ssh: Arc<dyn SshService>, tailscale: GetTailscaleStatus) -> Self {
        Self { ssh, tailscale }
    }

    pub async fn execute(&self) -> Result<SshAccess, DomainError> {
        Ok(SshAccess {
            status: self.ssh.status().await?,
            tailnet_connected: tailnet_connected(&self.tailscale).await,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use lar_domain::tailscale::TailscaleState;

    use super::super::fakes::{FakeSsh, tailscale};
    use super::*;

    #[tokio::test]
    async fn tailnet_counts_only_when_running_with_an_address() {
        let ssh = Arc::new(FakeSsh::installed());
        let (client, get) = tailscale(TailscaleState::Running);
        let read = GetSshAccess::new(ssh, get);
        assert!(!read.execute().await.unwrap().tailnet_connected);
        client.status.lock().unwrap().ips = vec![IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1))];
        let access = read.execute().await.unwrap();
        assert!(access.tailnet_connected);
        assert!(access.status.installed);
    }
}
