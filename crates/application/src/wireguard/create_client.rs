//! Use case: add a device.

use lar_domain::DomainError;
use lar_domain::wireguard::{ClientName, WgClient};

use super::Wireguard;

/// Use case: gives the device the next free address and fresh keys. A server
/// that is on takes it at once, without dropping the others.
#[derive(Debug, Clone)]
pub struct CreateClient {
    wg: Wireguard,
}

impl CreateClient {
    pub fn new(wg: Wireguard) -> Self {
        Self { wg }
    }

    pub async fn execute(&self, name: &str) -> Result<WgClient, DomainError> {
        let name = ClientName::new(name)?;
        let _turn = self.wg.turn().await;
        let server = self.wg.server().await?;
        let clients = self.wg.store.clients().await?;
        let address = server
            .settings
            .client_addresses()
            .find(|a| clients.iter().all(|c| c.address != *a))
            .ok_or_else(|| {
                DomainError::conflict("wireguard_network_full", "the VPN network has no free address")
            })?;
        let keys = self.wg.keys.pair()?;
        let preshared = self.wg.keys.preshared()?;
        let client = self
            .wg
            .store
            .insert_client(&name, address, &keys, &preshared)
            .await?;
        self.wg.sync_peers(&server).await?;
        Ok(client)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn hands_out_addresses_in_order_and_goes_live() {
        let world = World::running().await;
        let create = CreateClient::new(world.wg());
        let a = create.execute("phone").await.unwrap();
        let b = create.execute("laptop").await.unwrap();
        assert_eq!(a.address.to_string(), "10.14.0.2");
        assert_eq!(b.address.to_string(), "10.14.0.3");
        assert!(world.host.last_sync().contains("AllowedIPs = 10.14.0.3/32"));
        let e = create.execute(" ").await.unwrap_err();
        assert_eq!(e.code(), Some("wireguard_client_name"));
    }

    #[tokio::test]
    async fn needs_a_server_first() {
        let world = World::empty();
        let e = CreateClient::new(world.wg()).execute("phone").await.unwrap_err();
        assert_eq!(e.code(), Some("wireguard_not_configured"));
    }
}
