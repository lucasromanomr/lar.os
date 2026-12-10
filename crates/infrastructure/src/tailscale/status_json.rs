//! Reads `tailscale status --json` into the domain's status.

use std::collections::HashMap;
use std::net::IpAddr;

use lar_domain::DomainError;
use lar_domain::tailscale::{TailscalePeer, TailscaleState, TailscaleStatus};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StatusJson {
    #[serde(default)]
    backend_state: String,
    #[serde(rename = "AuthURL", default)]
    auth_url: String,
    #[serde(rename = "Self")]
    me: Option<PeerJson>,
    current_tailnet: Option<TailnetJson>,
    #[serde(default)]
    cert_domains: Option<Vec<String>>,
    #[serde(default)]
    peer: Option<HashMap<String, PeerJson>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TailnetJson {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PeerJson {
    #[serde(default)]
    host_name: String,
    #[serde(rename = "DNSName", default)]
    dns_name: String,
    #[serde(rename = "OS", default)]
    os: String,
    #[serde(default)]
    online: bool,
    #[serde(rename = "TailscaleIPs", default)]
    tailscale_ips: Option<Vec<IpAddr>>,
}

fn state(backend: &str) -> TailscaleState {
    match backend {
        "Running" => TailscaleState::Running,
        "Stopped" => TailscaleState::Stopped,
        "NeedsLogin" | "NeedsMachineAuth" | "NoState" => TailscaleState::NeedsLogin,
        _ => TailscaleState::Starting,
    }
}

fn non_empty(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}

fn dns(name: &str) -> String {
    name.trim_end_matches('.').to_owned()
}

/// Parses the client's JSON. Unknown fields are ignored; peers come sorted by name.
pub(super) fn parse(json: &[u8]) -> Result<TailscaleStatus, DomainError> {
    let raw: StatusJson =
        serde_json::from_slice(json).map_err(|e| DomainError::external("tailscale status", e))?;
    let mut peers: Vec<TailscalePeer> = raw
        .peer
        .unwrap_or_default()
        .into_values()
        .map(|p| TailscalePeer {
            dns_name: dns(&p.dns_name),
            name: p.host_name,
            os: p.os,
            online: p.online,
            ips: p.tailscale_ips.unwrap_or_default(),
        })
        .collect();
    peers.sort_by(|a, b| a.name.cmp(&b.name));
    let me = raw.me;
    Ok(TailscaleStatus {
        state: state(&raw.backend_state),
        // Only a web link is ever shown to the owner as a sign-in link.
        auth_url: non_empty(raw.auth_url).filter(|u| u.starts_with("https://")),
        hostname: me.as_ref().and_then(|m| non_empty(m.host_name.clone())),
        dns_name: me.as_ref().and_then(|m| non_empty(dns(&m.dns_name))),
        ips: me.and_then(|m| m.tailscale_ips).unwrap_or_default(),
        tailnet: raw.current_tailnet.and_then(|t| non_empty(t.name)),
        https_enabled: raw.cert_domains.is_some_and(|d| !d.is_empty()),
        peers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_node_with_https_and_peers() {
        let json = br#"{
            "Version": "1.90.0",
            "BackendState": "Running",
            "AuthURL": "",
            "Self": {"HostName": "lar", "DNSName": "lar.tail1.ts.net.", "OS": "linux",
                     "Online": true, "TailscaleIPs": ["100.64.0.1", "fd7a:115c:a1e0::1"]},
            "CurrentTailnet": {"Name": "owner@example.com", "MagicDNSSuffix": "tail1.ts.net"},
            "CertDomains": ["lar.tail1.ts.net"],
            "Peer": {
                "nodekey:b": {"HostName": "phone", "DNSName": "phone.tail1.ts.net.", "OS": "iOS",
                              "Online": false, "TailscaleIPs": ["100.64.0.3"]},
                "nodekey:a": {"HostName": "laptop", "DNSName": "laptop.tail1.ts.net.", "OS": "macOS",
                              "Online": true, "TailscaleIPs": ["100.64.0.2"]}
            }
        }"#;
        let s = parse(json).unwrap();
        assert_eq!(s.state, TailscaleState::Running);
        assert_eq!(s.dns_name.as_deref(), Some("lar.tail1.ts.net"));
        assert_eq!(s.certificate_name(), Some("lar.tail1.ts.net"));
        assert_eq!(s.ips.len(), 2);
        assert_eq!(s.tailnet.as_deref(), Some("owner@example.com"));
        let names: Vec<&str> = s.peers.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["laptop", "phone"]);
        assert!(s.auth_url.is_none());
    }

    #[test]
    fn waiting_for_sign_in() {
        let json = br#"{"BackendState": "NeedsLogin", "AuthURL": "https://login.tailscale.com/a/abc123",
                        "Self": null, "CurrentTailnet": null, "CertDomains": null, "Peer": null}"#;
        let s = parse(json).unwrap();
        assert_eq!(s.state, TailscaleState::NeedsLogin);
        assert_eq!(
            s.auth_url.as_deref(),
            Some("https://login.tailscale.com/a/abc123")
        );
        assert!(!s.https_enabled && s.peers.is_empty());
    }

    #[test]
    fn only_https_sign_in_links() {
        let s = parse(br#"{"BackendState": "NeedsLogin", "AuthURL": "javascript:alert(1)"}"#).unwrap();
        assert!(s.auth_url.is_none());
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(parse(b"failed to connect").is_err());
    }
}
