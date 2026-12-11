use std::net::Ipv4Addr;

use time::OffsetDateTime;

use super::super::{
    ClientName, DnsServers, Endpoint, KeyPair, PublicKey, SecretKey, ServerSettings, WgClientId,
};
use super::*;

fn pair(n: u8) -> KeyPair {
    KeyPair {
        private: SecretKey::from_bytes([n; 32]),
        public: PublicKey::from_bytes([n + 100; 32]),
    }
}

fn server(route_all: bool) -> StoredServer {
    StoredServer {
        settings: ServerSettings::new(
            Endpoint::parse("casa.example.com").unwrap(),
            51822,
            Ipv4Net::parse("10.14.0.0/24").unwrap(),
            route_all,
            DnsServers::parse("1.1.1.1").unwrap(),
        )
        .unwrap(),
        keys: pair(1),
        enabled: true,
    }
}

fn client(id: i64, enabled: bool) -> WgClient {
    WgClient {
        id: WgClientId(id),
        name: ClientName::new(&format!("phone {id}")).unwrap(),
        address: Ipv4Addr::new(10, 14, 0, 1 + id as u8),
        keys: pair(10 + id as u8),
        preshared: SecretKey::from_bytes([50; 32]),
        enabled,
        created_at: OffsetDateTime::UNIX_EPOCH,
    }
}

#[test]
fn server_files_hold_only_enabled_devices() {
    let cfg = server_config(&server(false), &[client(1, true), client(2, false)]);
    assert!(cfg.quick.contains("Address = 10.14.0.1/24"));
    assert!(cfg.quick.contains("ListenPort = 51822"));
    assert!(cfg.quick.contains("-s 10.14.0.0/24 ! -o %i -j MASQUERADE"));
    assert!(cfg.quick.contains("AllowedIPs = 10.14.0.2/32"));
    assert!(!cfg.quick.contains("10.14.0.3/32"));
    assert_eq!(cfg.quick.matches("[Peer]").count(), 1);
    // `wg syncconf` refuses wg-quick fields.
    assert!(!cfg.sync.contains("Address") && !cfg.sync.contains("PostUp"));
    assert!(cfg.sync.contains("AllowedIPs = 10.14.0.2/32"));
    assert_eq!(format!("{cfg:?}"), "ServerConfig(..)");
}

#[test]
fn device_file_reaches_the_home_network_or_everything() {
    let lan = [Ipv4Net::parse("192.168.8.0/24").unwrap()];
    let key = PublicKey::from_bytes([101; 32]);
    let home = client_config(&server(false), &key, &client(1, true), &lan);
    assert!(home.contains("Address = 10.14.0.2/32"));
    assert!(home.contains("DNS = 1.1.1.1"));
    assert!(home.contains("AllowedIPs = 10.14.0.0/24, 192.168.8.0/24"));
    assert!(home.contains("Endpoint = casa.example.com:51822"));
    assert!(home.contains(&format!("PublicKey = {}", key.to_base64())));
    let all = client_config(&server(true), &key, &client(1, true), &lan);
    assert!(all.contains("AllowedIPs = 0.0.0.0/0, ::/0"));
}
