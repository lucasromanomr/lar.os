//! Use case: remove a device for good.

use lar_domain::DomainError;
use lar_domain::wireguard::WgClientId;

use super::Wireguard;

/// Use case: delete a device; it can no longer connect from that moment.
#[derive(Debug, Clone)]
pub struct DeleteClient {
    wg: Wireguard,
}

impl DeleteClient {
    pub fn new(wg: Wireguard) -> Self {
        Self { wg }
    }

    pub async fn execute(&self, id: WgClientId) -> Result<(), DomainError> {
        let _turn = self.wg.turn().await;
        let server = self.wg.server().await?;
        self.wg.store.delete_client(id).await?;
        self.wg.sync_peers(&server).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::CreateClient;
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn removes_the_peer_live() {
        let world = World::running().await;
        let phone = CreateClient::new(world.wg()).execute("phone").await.unwrap();
        DeleteClient::new(world.wg()).execute(phone.id).await.unwrap();
        assert!(!world.host.last_sync().contains("phone"));
        assert!(matches!(
            DeleteClient::new(world.wg()).execute(phone.id).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
