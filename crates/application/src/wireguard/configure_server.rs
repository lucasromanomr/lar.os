//! Use case: set the server up, change its settings, turn it on or off.

use lar_domain::DomainError;
use lar_domain::wireguard::{
    DnsServers, Endpoint, Ipv4Net, ServerSettings, StoredServer, check_port, check_subnet, server_config,
};

use super::Wireguard;

/// The form as the owner sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInput {
    pub enabled: bool,
    pub endpoint: String,
    pub port: u16,
    pub subnet: String,
    pub route_all: bool,
    pub dns: String,
}

/// Use case: saves the settings and makes the interface follow them. The
/// first call makes the server's key pair; later ones keep it, so devices
/// already set up stay valid.
#[derive(Debug, Clone)]
pub struct ConfigureServer {
    wg: Wireguard,
}

impl ConfigureServer {
    pub fn new(wg: Wireguard) -> Self {
        Self { wg }
    }

    pub async fn execute(&self, input: ServerInput) -> Result<(), DomainError> {
        let settings = settings(&input)?;
        let _turn = self.wg.turn().await;
        let host = &self.wg.host;
        if input.enabled && !host.tools_installed().await {
            return Err(DomainError::unavailable_rule(
                "wireguard_not_installed",
                "wireguard-tools is not installed",
            ));
        }
        let link = host.link().await?;
        let own_port = link.running.then_some(link.listen_port).flatten();
        let neighbours = self.wg.neighbours().await?;
        check_port(settings.port, &neighbours.taken, own_port)?;
        check_subnet(&settings.subnet, &host.routes().await?)?;
        let old = self.wg.store.server().await?;
        let clients = self.wg.store.clients().await?;
        if let Some(old) = &old
            && old.settings.subnet != settings.subnet
            && !clients.is_empty()
        {
            return Err(DomainError::conflict(
                "wireguard_subnet_has_devices",
                "remove the devices before changing the VPN network",
            ));
        }
        let restart = !link.running
            || old
                .as_ref()
                .is_none_or(|o| o.settings.port != settings.port || o.settings.subnet != settings.subnet);
        let keys = match old {
            Some(o) => o.keys,
            None => self.wg.keys.pair()?,
        };
        let server = StoredServer {
            settings,
            keys,
            enabled: input.enabled,
        };
        self.wg.store.save_server(&server).await?;
        if server.enabled {
            host.apply(&server_config(&server, &clients), restart).await
        } else {
            host.stop().await
        }
    }
}

fn settings(input: &ServerInput) -> Result<ServerSettings, DomainError> {
    let subnet = Ipv4Net::parse(&input.subnet).ok_or_else(|| {
        DomainError::invalid("wireguard_bad_subnet", "write the network as 10.14.0.0/24")
            .with("subnet", &input.subnet)
    })?;
    ServerSettings::new(
        Endpoint::parse(&input.endpoint)?,
        input.port,
        subnet,
        input.route_all,
        DnsServers::parse(&input.dns)?,
    )
}

#[cfg(test)]
#[path = "configure_server_tests.rs"]
mod tests;
