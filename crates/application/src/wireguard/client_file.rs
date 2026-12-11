//! Use case: the `.conf` file of a device (also the text of its QR code).

use lar_domain::DomainError;
use lar_domain::wireguard::{WgClientId, client_config};

use super::Wireguard;

/// A device's configuration with the file name it is saved under.
#[derive(Clone, PartialEq, Eq)]
pub struct ClientFile {
    /// File name without `.conf`, safe as a tunnel name in the WireGuard apps.
    pub stem: String,
    pub text: String,
}

impl std::fmt::Debug for ClientFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientFile")
            .field("stem", &self.stem)
            .finish_non_exhaustive()
    }
}

/// Use case: builds the device's file from the current settings, so a new
/// address or DNS shows up the next time it is downloaded.
#[derive(Debug, Clone)]
pub struct GetClientFile {
    wg: Wireguard,
}

impl GetClientFile {
    pub fn new(wg: Wireguard) -> Self {
        Self { wg }
    }

    pub async fn execute(&self, id: WgClientId) -> Result<ClientFile, DomainError> {
        let server = self.wg.server().await?;
        let client = self
            .wg
            .store
            .clients()
            .await?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("device {}", id.0)))?;
        let lan = self.wg.lan().await?;
        Ok(ClientFile {
            stem: client.name.file_stem(),
            text: client_config(&server, &server.keys.public, &client, &lan),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::CreateClient;
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn builds_the_file_with_the_home_network() {
        let world = World::running().await;
        let phone = CreateClient::new(world.wg())
            .execute("iPhone do Lucas")
            .await
            .unwrap();
        let file = GetClientFile::new(world.wg()).execute(phone.id).await.unwrap();
        assert_eq!(file.stem, "iPhone-do-Lucas");
        assert!(file.text.contains("AllowedIPs = 10.14.0.0/24, 192.168.8.0/24"));
        assert!(file.text.contains("Endpoint = casa.example.com:51822"));
        assert!(!format!("{file:?}").contains("PrivateKey"));
        assert!(matches!(
            GetClientFile::new(world.wg()).execute(WgClientId(99)).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
