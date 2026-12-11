//! Use case: turn a device off or on without deleting it.

use lar_domain::DomainError;
use lar_domain::wireguard::WgClientId;

use super::Wireguard;

/// Use case: an off device stays in the list but cannot connect.
#[derive(Debug, Clone)]
pub struct SetClientEnabled {
    wg: Wireguard,
}

impl SetClientEnabled {
    pub fn new(wg: Wireguard) -> Self {
        Self { wg }
    }

    pub async fn execute(&self, id: WgClientId, enabled: bool) -> Result<(), DomainError> {
        let _turn = self.wg.turn().await;
        let server = self.wg.server().await?;
        self.wg.store.set_client_enabled(id, enabled).await?;
        self.wg.sync_peers(&server).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::CreateClient;
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn off_devices_leave_the_server_peers() {
        let world = World::running().await;
        let phone = CreateClient::new(world.wg()).execute("phone").await.unwrap();
        SetClientEnabled::new(world.wg())
            .execute(phone.id, false)
            .await
            .unwrap();
        assert!(!world.host.last_sync().contains("# phone"));
        SetClientEnabled::new(world.wg())
            .execute(phone.id, true)
            .await
            .unwrap();
        assert!(world.host.last_sync().contains("# phone"));
    }
}
