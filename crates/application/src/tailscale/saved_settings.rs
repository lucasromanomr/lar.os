//! Use case: what LarOS keeps for turning Tailscale back on, and what depends on it.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::ssh::SshService;
use lar_domain::tailscale::{DeviceName, TailscaleClient, TailscaleSettingsStore};

/// The kept options as the settings page shows them. The key itself never
/// leaves the server: only whether one is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailscaleSettings {
    /// LarOS has kept options from an earlier sign-in (otherwise they were
    /// read from the client and are a best guess).
    pub saved: bool,
    /// An auth key is kept for signing in again.
    pub has_key: bool,
    pub hostname: Option<DeviceName>,
    pub ssh: bool,
    pub exit_node: bool,
    pub advertise_lan: bool,
    /// SSH only takes sign-ins over the tailnet, so Tailscale can't be turned off.
    pub ssh_needs_tailnet: bool,
}

/// Use case: read the kept settings (or the client's own when nothing is kept).
#[derive(Clone)]
pub struct GetTailscaleSettings {
    client: Arc<dyn TailscaleClient>,
    settings: Arc<dyn TailscaleSettingsStore>,
    ssh: Arc<dyn SshService>,
}

impl std::fmt::Debug for GetTailscaleSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetTailscaleSettings").finish_non_exhaustive()
    }
}

impl GetTailscaleSettings {
    pub fn new(
        client: Arc<dyn TailscaleClient>,
        settings: Arc<dyn TailscaleSettingsStore>,
        ssh: Arc<dyn SshService>,
    ) -> Self {
        Self {
            client,
            settings,
            ssh,
        }
    }

    pub async fn execute(&self) -> Result<TailscaleSettings, DomainError> {
        let kept = self.settings.load().await?;
        let saved = kept.is_some();
        let options = match kept {
            Some(kept) => kept,
            // Unreadable client settings (not installed, service down) are no error here.
            None => self
                .client
                .current_options()
                .await
                .ok()
                .flatten()
                .unwrap_or_default(),
        };
        // Same for SSH: a machine that can't tell has nothing that depends on the tailnet.
        let ssh_needs_tailnet = self.ssh.status().await.is_ok_and(|s| s.needs_tailnet());
        Ok(TailscaleSettings {
            saved,
            has_key: options.auth_key.is_some(),
            hostname: options.hostname,
            ssh: options.ssh,
            exit_node: options.exit_node,
            advertise_lan: options.advertise_lan,
            ssh_needs_tailnet,
        })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::{TailscaleState, UpOptions};

    use super::super::fake::{FakeClient, MemorySettings};
    use super::*;
    use crate::ssh::fakes::FakeSsh;

    #[tokio::test]
    async fn shows_the_kept_options_and_what_depends_on_tailscale() {
        let ssh = FakeSsh::installed();
        {
            let mut s = ssh.status.lock().unwrap();
            s.running = true;
            s.tailnet_only = true;
        }
        let settings = Arc::new(MemorySettings::with_key("tskey-auth-k123-ABCdef456"));
        let got = GetTailscaleSettings::new(
            Arc::new(FakeClient::new(TailscaleState::Stopped)),
            settings,
            Arc::new(ssh),
        )
        .execute()
        .await
        .unwrap();
        assert!(got.saved && got.has_key && got.ssh_needs_tailnet);
    }

    #[tokio::test]
    async fn reads_the_client_before_anything_is_kept() {
        let fake = FakeClient::new(TailscaleState::Running);
        *fake.current.lock().unwrap() = Some(UpOptions {
            advertise_lan: true,
            ..UpOptions::default()
        });
        let got = GetTailscaleSettings::new(
            Arc::new(fake),
            Arc::new(MemorySettings::default()),
            Arc::new(FakeSsh::default()),
        )
        .execute()
        .await
        .unwrap();
        assert!(!got.saved && !got.has_key && got.advertise_lan && !got.ssh_needs_tailnet);
    }
}
