//! Use case: everything the WireGuard group shows.

use lar_domain::DomainError;
use lar_domain::wireguard::{
    ForeignTunnel, Ipv4Net, PeerStats, StoredServer, WgClient, suggest_port, suggest_subnet,
};

use super::Wireguard;

/// A device with what the kernel says about it (none while the server is off).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientView {
    pub client: WgClient,
    pub stats: Option<PeerStats>,
}

/// The state of the VPN as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireguardOverview {
    pub tools_installed: bool,
    /// `None` before the first setup.
    pub server: Option<StoredServer>,
    pub running: bool,
    pub clients: Vec<ClientView>,
    /// Other WireGuard servers on this machine, left alone.
    pub foreign: Vec<ForeignTunnel>,
    /// A free port and network for the form, LarOS's own counting as free.
    pub suggested_port: u16,
    pub suggested_subnet: Ipv4Net,
    /// Home networks devices reach in "home network only" mode.
    pub lan: Vec<Ipv4Net>,
}

/// Use case: read the server, its devices with their traffic, and its neighbours.
#[derive(Debug, Clone)]
pub struct GetWireguard {
    wg: Wireguard,
}

impl GetWireguard {
    pub fn new(wg: Wireguard) -> Self {
        Self { wg }
    }

    pub async fn execute(&self) -> Result<WireguardOverview, DomainError> {
        let host = &self.wg.host;
        let link = host.link().await?;
        let neighbours = self.wg.neighbours().await?;
        let routes = host.routes().await?;
        let clients = self.wg.store.clients().await?;
        let own_port = link.running.then_some(link.listen_port).flatten();
        let clients = clients
            .into_iter()
            .map(|client| {
                let stats = link
                    .peers
                    .iter()
                    .find(|p| p.public_key == client.keys.public)
                    .cloned();
                ClientView { client, stats }
            })
            .collect();
        Ok(WireguardOverview {
            tools_installed: host.tools_installed().await,
            server: self.wg.store.server().await?,
            running: link.running,
            clients,
            foreign: neighbours.foreign,
            suggested_port: suggest_port(&neighbours.taken, own_port),
            suggested_subnet: suggest_subnet(&routes),
            lan: self.wg.lan().await?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::CreateClient;
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn suggests_around_wg_easy_and_joins_traffic() {
        let world = World::empty();
        let first = GetWireguard::new(world.wg()).execute().await.unwrap();
        assert!(first.server.is_none());
        assert_eq!(first.suggested_port, 51822);
        assert_eq!(first.suggested_subnet.to_string(), "10.14.0.0/24");
        assert_eq!(first.foreign.len(), 1);
        assert_eq!(first.foreign[0].ports, vec![51820]);

        let world = World::running().await;
        let phone = CreateClient::new(world.wg()).execute("phone").await.unwrap();
        world.host.traffic(&phone.keys.public, 10, 20);
        let view = GetWireguard::new(world.wg()).execute().await.unwrap();
        assert!(view.running);
        assert_eq!(view.suggested_port, 51822); // its own port stays free
        let stats = view.clients[0].stats.as_ref().unwrap();
        assert_eq!((stats.rx_bytes, stats.tx_bytes), (10, 20));
        assert_eq!(view.lan.len(), 1);
    }
}
