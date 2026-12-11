use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lar_domain::DomainError;
use lar_domain::ssh::{SshService, SshSettings, SshStep, plan_ssh_change};

use super::{GetSshAccess, SshAccess, tailnet_connected};
use crate::tailscale::GetTailscaleStatus;

/// Use case: switch the SSH server on or off and limit it to the tailnet.
/// One change at a time; a second one while the first runs is a `Conflict`.
#[derive(Clone)]
pub struct UpdateSshAccess {
    ssh: Arc<dyn SshService>,
    tailscale: GetTailscaleStatus,
    busy: Arc<AtomicBool>,
}

impl std::fmt::Debug for UpdateSshAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateSshAccess").finish_non_exhaustive()
    }
}

impl UpdateSshAccess {
    pub fn new(ssh: Arc<dyn SshService>, tailscale: GetTailscaleStatus) -> Self {
        Self {
            ssh,
            tailscale,
            busy: Arc::default(),
        }
    }

    /// Applies the steps of [`plan_ssh_change`] in order and answers the new state.
    pub async fn execute(&self, wanted: SshSettings) -> Result<SshAccess, DomainError> {
        if self.busy.swap(true, Ordering::AcqRel) {
            return Err(DomainError::Conflict("an SSH change is already running".into()));
        }
        let result = self.apply(wanted).await;
        self.busy.store(false, Ordering::Release);
        result?;
        GetSshAccess::new(self.ssh.clone(), self.tailscale.clone())
            .execute()
            .await
    }

    async fn apply(&self, wanted: SshSettings) -> Result<(), DomainError> {
        let now = self.ssh.status().await?;
        let connected = tailnet_connected(&self.tailscale).await;
        for step in plan_ssh_change(&now, wanted, connected)? {
            match step {
                SshStep::Stop => self.ssh.set_running(false).await?,
                SshStep::RestrictToTailnet => self.ssh.set_tailnet_only(true).await?,
                SshStep::AllowAllNetworks => self.ssh.set_tailnet_only(false).await?,
                SshStep::Start => self.ssh.set_running(true).await?,
            }
            tracing::info!(?step, "ssh access changed");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use lar_domain::tailscale::TailscaleState;

    use super::super::fakes::{FakeSsh, tailscale};
    use super::*;

    fn wanted(enabled: bool, tailnet_only: bool) -> SshSettings {
        SshSettings {
            enabled,
            tailnet_only,
        }
    }

    #[tokio::test]
    async fn restricts_then_starts_and_answers_the_new_state() {
        let ssh = Arc::new(FakeSsh::installed());
        let (client, get) = tailscale(TailscaleState::Running);
        client.status.lock().unwrap().ips = vec![IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1))];
        let update = UpdateSshAccess::new(ssh.clone(), get);
        let access = update.execute(wanted(true, true)).await.unwrap();
        assert_eq!(access.status.settings(), wanted(true, true));
        assert_eq!(ssh.calls(), ["tailnet_only true", "running true"]);
    }

    #[tokio::test]
    async fn refuses_the_restriction_without_tailscale_and_changes_nothing() {
        let ssh = Arc::new(FakeSsh::installed());
        let (_, get) = tailscale(TailscaleState::NotInstalled);
        let e = UpdateSshAccess::new(ssh.clone(), get)
            .execute(wanted(true, true))
            .await
            .unwrap_err();
        assert_eq!(e.code(), Some("ssh_tailnet_not_connected"));
        assert!(ssh.calls().is_empty());
    }

    #[tokio::test]
    async fn a_failed_step_frees_the_slot() {
        let ssh = Arc::new(FakeSsh::installed());
        *ssh.fail.lock().unwrap() = true;
        let (_, get) = tailscale(TailscaleState::NotInstalled);
        let update = UpdateSshAccess::new(ssh.clone(), get);
        assert!(update.execute(wanted(true, false)).await.is_err());
        *ssh.fail.lock().unwrap() = false;
        assert!(update.execute(wanted(true, false)).await.unwrap().status.running);
    }
}
