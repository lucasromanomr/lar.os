//! Reads `wg show <interface> dump`: one line for the interface, then one
//! per peer, fields separated by tabs.

use lar_domain::wireguard::{PeerStats, PublicKey, WireguardLink};
use time::OffsetDateTime;

/// The interface's port and its peers. Lines that do not parse are skipped.
pub(super) fn parse_dump(text: &str) -> WireguardLink {
    let mut lines = text.lines();
    // private-key, public-key, listen-port, fwmark
    let listen_port = lines
        .next()
        .and_then(|l| l.split('\t').nth(2))
        .and_then(|p| p.parse().ok());
    let peers = lines.filter_map(peer).collect();
    WireguardLink {
        running: true,
        listen_port,
        peers,
    }
}

/// public-key, preshared-key, endpoint, allowed-ips, latest-handshake, rx, tx, keepalive
fn peer(line: &str) -> Option<PeerStats> {
    let f: Vec<&str> = line.split('\t').collect();
    if f.len() < 7 {
        return None;
    }
    let handshake: i64 = f[4].parse().ok()?;
    Some(PeerStats {
        public_key: PublicKey::parse(f[0]).ok()?,
        endpoint: (f[2] != "(none)").then(|| f[2].to_owned()),
        latest_handshake: (handshake > 0)
            .then(|| OffsetDateTime::from_unix_timestamp(handshake).ok())
            .flatten(),
        rx_bytes: f[5].parse().ok()?,
        tx_bytes: f[6].parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "HIgo9xNzJMWLKASShiTqIybxZ0U3wGLiUeJ1PKf8ykw=";

    #[test]
    fn reads_port_and_peers() {
        let text = format!(
            "priv\tpub\t51822\toff\n\
             {KEY}\tpsk\t203.0.113.7:4321\t10.14.0.2/32\t1765400000\t1024\t2048\toff\n\
             {KEY}\tpsk\t(none)\t10.14.0.3/32\t0\t0\t0\toff\n\
             broken line\n"
        );
        let link = parse_dump(&text);
        assert!(link.running);
        assert_eq!(link.listen_port, Some(51822));
        assert_eq!(link.peers.len(), 2);
        let first = &link.peers[0];
        assert_eq!(first.endpoint.as_deref(), Some("203.0.113.7:4321"));
        assert_eq!(first.latest_handshake.unwrap().unix_timestamp(), 1765400000);
        assert_eq!((first.rx_bytes, first.tx_bytes), (1024, 2048));
        assert!(link.peers[1].endpoint.is_none() && link.peers[1].latest_handshake.is_none());
    }
}
