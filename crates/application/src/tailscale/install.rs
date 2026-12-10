//! Use case: install the Tailscale client.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lar_domain::DomainError;
use lar_domain::tailscale::{TailscaleClient, TailscaleState};

/// Use case: install Tailscale with the official installer. One install at a
/// time; installing over an existing client is refused.
#[derive(Clone)]
pub struct InstallTailscale {
    client: Arc<dyn TailscaleClient>,
    running: Arc<AtomicBool>,
}

impl std::fmt::Debug for InstallTailscale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InstallTailscale").finish_non_exhaustive()
    }
}

/// Clears the "running" flag however the install ends.
struct Running(Arc<AtomicBool>);
impl Drop for Running {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl InstallTailscale {
    pub fn new(client: Arc<dyn TailscaleClient>) -> Self {
        Self {
            client,
            running: Arc::default(),
        }
    }

    /// Checks that an install makes sense now. The caller runs [`Self::execute`]
    /// next, usually in the background.
    pub async fn prepare(&self) -> Result<(), DomainError> {
        if self.running.load(Ordering::SeqCst) {
            return Err(DomainError::Conflict(
                "Tailscale is already being installed".into(),
            ));
        }
        match self.client.status().await?.state {
            TailscaleState::NotInstalled => Ok(()),
            _ => Err(DomainError::Conflict("Tailscale is already installed".into())),
        }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(DomainError::Conflict(
                "Tailscale is already being installed".into(),
            ));
        }
        let _running = Running(self.running.clone());
        self.client.install().await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::FakeClient;
    use super::*;

    #[tokio::test]
    async fn installs_once() {
        let fake = FakeClient::new(TailscaleState::NotInstalled);
        let install = InstallTailscale::new(Arc::new(fake.clone()));
        install.prepare().await.unwrap();
        install.execute().await.unwrap();
        assert_eq!(fake.calls(), ["install"]);
        assert!(matches!(install.prepare().await, Err(DomainError::Conflict(_))));
    }
}
