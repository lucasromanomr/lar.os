//! Use case: turn Tailscale back on with what was kept, in one tap.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::{TailscaleClient, TailscaleSettingsStore, UpOptions};

use super::ConnectTailscale;

/// Use case: `up` again with the kept options (and the kept key when the
/// server must sign in again). Before anything was kept (a server joined by an
/// older LarOS) the options come from the client's own settings, so turning it
/// back on never resets the name, SSH or the advertised network.
#[derive(Clone)]
pub struct ResumeTailscale {
    client: Arc<dyn TailscaleClient>,
    settings: Arc<dyn TailscaleSettingsStore>,
    connect: ConnectTailscale,
}

impl std::fmt::Debug for ResumeTailscale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResumeTailscale").finish_non_exhaustive()
    }
}

impl ResumeTailscale {
    pub fn new(client: Arc<dyn TailscaleClient>, settings: Arc<dyn TailscaleSettingsStore>) -> Self {
        let connect = ConnectTailscale::new(client.clone(), settings.clone());
        Self {
            client,
            settings,
            connect,
        }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        let options = match self.settings.load().await? {
            Some(kept) => kept,
            None => self.client.current_options().await?.unwrap_or_default(),
        };
        // No key typed: ConnectTailscale keeps the stored one and uses it when needed.
        let options = UpOptions {
            auth_key: None,
            ..options
        };
        self.connect.execute(&options, false).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::{DeviceName, TailscaleState};

    use super::super::fake::{FakeClient, MemorySettings};
    use super::*;

    #[tokio::test]
    async fn uses_the_kept_options_and_key() {
        let fake = FakeClient::new(TailscaleState::NeedsLogin);
        let settings = Arc::new(MemorySettings::with_key("tskey-auth-k123-ABCdef456"));
        ResumeTailscale::new(Arc::new(fake.clone()), settings.clone())
            .execute()
            .await
            .unwrap();
        assert_eq!(fake.calls(), ["up ssh=false key=true"]);
        assert!(settings.get().unwrap().auth_key.is_some());
    }

    #[tokio::test]
    async fn falls_back_to_the_clients_own_settings_and_keeps_them() {
        let fake = FakeClient::new(TailscaleState::Stopped);
        let current = UpOptions {
            hostname: Some(DeviceName::parse("lar-pi").unwrap()),
            ssh: true,
            ..UpOptions::default()
        };
        *fake.current.lock().unwrap() = Some(current.clone());
        let settings = Arc::new(MemorySettings::default());
        ResumeTailscale::new(Arc::new(fake.clone()), settings.clone())
            .execute()
            .await
            .unwrap();
        assert_eq!(fake.calls(), ["up ssh=true key=false"]);
        assert_eq!(settings.get(), Some(current));
    }
}
