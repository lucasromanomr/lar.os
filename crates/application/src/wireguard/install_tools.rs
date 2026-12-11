//! Use case: install `wireguard-tools` on the machine.

use lar_domain::DomainError;

use super::Wireguard;

/// Use case: install the WireGuard tools; a no-op when they are there.
#[derive(Debug, Clone)]
pub struct InstallWireguardTools {
    wg: Wireguard,
}

impl InstallWireguardTools {
    pub fn new(wg: Wireguard) -> Self {
        Self { wg }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        let _turn = self.wg.turn().await;
        if self.wg.host.tools_installed().await {
            return Ok(());
        }
        self.wg.host.install_tools().await
    }
}
