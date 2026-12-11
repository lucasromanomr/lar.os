//! The configuration files built from the database: the server's
//! (`wg-quick` format, plus a copy `wg syncconf` accepts) and each device's.

use std::fmt::Write;

use super::{Ipv4Net, PublicKey, StoredServer, WgClient};

/// The server's configuration in the two forms the host needs.
#[derive(Clone, PartialEq, Eq)]
pub struct ServerConfig {
    /// `/etc/wireguard/larwg0.conf`, read by `wg-quick`.
    pub quick: String,
    /// Only the WireGuard fields, for `wg syncconf` (live peer changes).
    pub sync: String,
}

impl std::fmt::Debug for ServerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ServerConfig(..)") // holds private keys
    }
}

/// Builds the server's files from its settings and its enabled devices.
pub fn server_config(server: &StoredServer, clients: &[WgClient]) -> ServerConfig {
    let s = &server.settings;
    let mut head = String::from("[Interface]\n");
    let _ = writeln!(head, "PrivateKey = {}", server.keys.private.expose_base64());
    let _ = writeln!(head, "ListenPort = {}", s.port);
    let mut peers = String::new();
    for c in clients.iter().filter(|c| c.enabled) {
        let _ = writeln!(peers, "\n# {}", c.name.as_str());
        let _ = writeln!(peers, "[Peer]");
        let _ = writeln!(peers, "PublicKey = {}", c.keys.public.to_base64());
        let _ = writeln!(peers, "PresharedKey = {}", c.preshared.expose_base64());
        let _ = writeln!(peers, "AllowedIPs = {}/32", c.address);
    }
    let mut quick = head.clone();
    let _ = writeln!(quick, "Address = {}/{}", s.server_address(), s.subnet.prefix());
    for rule in routing_rules(&s.subnet) {
        quick.push_str(&rule);
        quick.push('\n');
    }
    ServerConfig {
        quick: format!("# Written by LarOS from its database; changes here are lost.\n{quick}{peers}"),
        sync: format!("{head}{peers}"),
    }
}

/// `PostUp`/`PostDown` lines: forwarding on, NAT for the tunnel network and
/// `FORWARD` accepts put first, ahead of Docker's rules.
fn routing_rules(subnet: &Ipv4Net) -> Vec<String> {
    let nat = format!("POSTROUTING -s {subnet} ! -o %i -j MASQUERADE");
    vec![
        "PostUp = sysctl -q -w net.ipv4.ip_forward=1".into(),
        format!("PostUp = iptables -t nat -A {nat}"),
        "PostUp = iptables -I FORWARD 1 -i %i -j ACCEPT".into(),
        "PostUp = iptables -I FORWARD 1 -o %i -j ACCEPT".into(),
        format!("PostDown = iptables -t nat -D {nat}"),
        "PostDown = iptables -D FORWARD -i %i -j ACCEPT".into(),
        "PostDown = iptables -D FORWARD -o %i -j ACCEPT".into(),
    ]
}

/// The `.conf` a device imports (also what its QR code holds). `lan` are the
/// home networks it reaches when not all traffic goes through the server.
pub fn client_config(
    server: &StoredServer,
    server_key: &PublicKey,
    client: &WgClient,
    lan: &[Ipv4Net],
) -> String {
    let s = &server.settings;
    let mut out = String::from("[Interface]\n");
    let _ = writeln!(out, "PrivateKey = {}", client.keys.private.expose_base64());
    let _ = writeln!(out, "Address = {}/32", client.address);
    if !s.dns.as_slice().is_empty() {
        let _ = writeln!(out, "DNS = {}", s.dns.joined());
    }
    let allowed = if s.route_all {
        "0.0.0.0/0, ::/0".to_owned()
    } else {
        let mut nets = vec![s.subnet];
        nets.extend(lan.iter().filter(|n| !n.overlaps(&s.subnet)).copied());
        nets.dedup();
        nets.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let _ = writeln!(out, "\n[Peer]");
    let _ = writeln!(out, "PublicKey = {}", server_key.to_base64());
    let _ = writeln!(out, "PresharedKey = {}", client.preshared.expose_base64());
    let _ = writeln!(out, "AllowedIPs = {allowed}");
    let _ = writeln!(out, "Endpoint = {}", s.endpoint.with_port(s.port));
    let _ = writeln!(out, "PersistentKeepalive = 25");
    out
}

#[cfg(test)]
mod tests;
