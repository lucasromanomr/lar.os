//! Use case: forget the kept auth key.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::TailscaleSettingsStore;

/// Use case: drop the kept auth key, keeping the other options. The server
/// stays on the tailnet; only a later sign-in needs a key or the link again.
#[derive(Clone)]
pub struct ForgetTailscaleKey {
    settings: Arc<dyn TailscaleSettingsStore>,
}

impl std::fmt::Debug for ForgetTailscaleKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ForgetTailscaleKey").finish_non_exhaustive()
    }
}

impl ForgetTailscaleKey {
    pub fn new(settings: Arc<dyn TailscaleSettingsStore>) -> Self {
        Self { settings }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        let Some(mut kept) = self.settings.load().await? else {
            return Ok(());
        };
        if kept.auth_key.take().is_some() {
            self.settings.save(&kept).await?;
            tracing::info!("tailscale auth key forgotten");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::MemorySettings;
    use super::*;

    #[tokio::test]
    async fn drops_only_the_key() {
        let settings = Arc::new(MemorySettings::with_key("tskey-auth-k123-ABCdef456"));
        ForgetTailscaleKey::new(settings.clone()).execute().await.unwrap();
        assert_eq!(settings.get(), Some(lar_domain::tailscale::UpOptions::default()));

        let empty = Arc::new(MemorySettings::default());
        ForgetTailscaleKey::new(empty.clone()).execute().await.unwrap();
        assert!(empty.get().is_none());
    }
}
