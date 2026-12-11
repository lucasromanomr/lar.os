//! What else on the machine could clash with LarOS's VPN.

use std::collections::BTreeSet;

use lar_domain::DomainError;
use lar_domain::apps::AppContainer;
use lar_domain::wireguard::ForeignTunnel;

use super::Wireguard;

/// Ports that are taken and the other WireGuard servers found.
#[derive(Debug, Default)]
pub(super) struct Neighbours {
    pub taken: BTreeSet<u16>,
    pub foreign: Vec<ForeignTunnel>,
}

/// UDP ports where a container is taken for a WireGuard server even when its
/// image name does not say so.
const WIREGUARD_PORTS: std::ops::RangeInclusive<u16> = 51820..=51830;

impl Wireguard {
    /// Sockets and published ports in use, and the WireGuard servers that are
    /// not LarOS's. Without Docker, containers are simply left out.
    pub(super) async fn neighbours(&self) -> Result<Neighbours, DomainError> {
        let mut taken = self.ports.taken().await?;
        let containers = match self.engine.list_containers().await {
            Ok(list) => list,
            Err(DomainError::Unavailable(_)) => Vec::new(),
            Err(e) => return Err(e),
        };
        taken.extend(
            containers
                .iter()
                .flat_map(|c| c.ports.iter().map(|p| p.host_port)),
        );
        let mut foreign: Vec<ForeignTunnel> = containers.iter().filter_map(container_tunnel).collect();
        foreign.extend(self.host.foreign_interfaces().await?);
        Ok(Neighbours { taken, foreign })
    }
}

/// The container as a WireGuard server, when it looks like one.
fn container_tunnel(c: &AppContainer) -> Option<ForeignTunnel> {
    let mut ports: Vec<u16> = c
        .ports
        .iter()
        .filter(|p| p.protocol.eq_ignore_ascii_case("udp"))
        .map(|p| p.host_port)
        .collect();
    ports.sort_unstable();
    ports.dedup();
    let image = c.image.to_ascii_lowercase();
    let by_image = image.contains("wg-easy") || image.contains("wireguard");
    let by_port = ports.iter().any(|p| WIREGUARD_PORTS.contains(p));
    (by_image || by_port).then(|| ForeignTunnel {
        name: c.name.trim_start_matches('/').to_owned(),
        image: Some(c.image.clone()),
        ports,
        running: c.state.is_running(),
    })
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{ContainerState, PublishedPort};

    use super::*;

    fn container(image: &str, ports: &[(u16, &str)]) -> AppContainer {
        AppContainer {
            id: "1".into(),
            name: "/lar-wireguard".into(),
            project: None,
            service: None,
            image: image.into(),
            state: ContainerState::Running,
            status: String::new(),
            ports: ports
                .iter()
                .map(|(p, proto)| PublishedPort {
                    host_port: *p,
                    container_port: *p,
                    protocol: (*proto).into(),
                })
                .collect(),
        }
    }

    #[test]
    fn spots_wireguard_containers() {
        let easy = container("ghcr.io/wg-easy/wg-easy:14", &[(51820, "udp"), (51821, "tcp")]);
        let t = container_tunnel(&easy).unwrap();
        assert_eq!(t.name, "lar-wireguard");
        assert_eq!(t.ports, vec![51820]);
        assert!(container_tunnel(&container("custom/vpn", &[(51825, "udp")])).is_some());
        assert!(container_tunnel(&container("nginx", &[(80, "tcp")])).is_none());
        assert!(container_tunnel(&container("pihole", &[(53, "udp")])).is_none());
    }
}
