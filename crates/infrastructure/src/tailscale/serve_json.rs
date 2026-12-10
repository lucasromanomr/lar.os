//! Reads `tailscale serve status --json` into the entries LarOS manages.

use std::collections::HashMap;

use lar_domain::DomainError;
use lar_domain::tailscale::ServedPort;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct ServeConfig {
    #[serde(default)]
    web: Option<HashMap<String, WebConfig>>,
    #[serde(default)]
    allow_funnel: Option<HashMap<String, bool>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WebConfig {
    #[serde(default)]
    handlers: Option<HashMap<String, Handler>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Handler {
    #[serde(default)]
    proxy: String,
}

/// The loopback port of a `http://127.0.0.1:<port>` proxy target; other targets
/// were not set up by LarOS.
fn loopback_port(proxy: &str) -> Option<u16> {
    proxy
        .strip_prefix("http://127.0.0.1:")?
        .trim_end_matches('/')
        .parse()
        .ok()
}

/// Entries whose root handler proxies to a loopback port, sorted by port.
/// Anything else in the config (files, other targets, TCP forwards) is left out.
pub(super) fn parse(json: &[u8]) -> Result<Vec<ServedPort>, DomainError> {
    let trimmed = json.trim_ascii();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let config: ServeConfig =
        serde_json::from_slice(trimmed).map_err(|e| DomainError::external("tailscale serve status", e))?;
    let funnel = config.allow_funnel.unwrap_or_default();
    let mut served: Vec<ServedPort> = config
        .web
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(host_port, web)| {
            let port = host_port.rsplit_once(':')?.1.parse().ok()?;
            let target_port = loopback_port(&web.handlers?.get("/")?.proxy)?;
            Some(ServedPort {
                port,
                target_port,
                funnel: funnel.get(&host_port).copied().unwrap_or(false),
            })
        })
        .collect();
    served.sort_by_key(|s| s.port);
    Ok(served)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lar_entries_only() {
        let json = br#"{
            "TCP": {"8443": {"HTTPS": true}, "10000": {"HTTPS": true}, "22": {"TCPForward": "127.0.0.1:22"}},
            "Web": {
                "lar.tail1.ts.net:8443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:41001"}}},
                "lar.tail1.ts.net:10000": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:41002"}}},
                "lar.tail1.ts.net:9000": {"Handlers": {"/": {"Path": "/srv/www"}}},
                "lar.tail1.ts.net:9100": {"Handlers": {"/": {"Proxy": "http://192.168.8.10:80"}}}
            },
            "AllowFunnel": {"lar.tail1.ts.net:10000": true}
        }"#;
        assert_eq!(
            parse(json).unwrap(),
            [
                ServedPort {
                    port: 8443,
                    target_port: 41_001,
                    funnel: false
                },
                ServedPort {
                    port: 10000,
                    target_port: 41_002,
                    funnel: true
                },
            ]
        );
    }

    #[test]
    fn empty_config() {
        assert!(parse(b"{}\n").unwrap().is_empty());
        assert!(parse(b"").unwrap().is_empty());
        assert!(parse(b"not json").is_err());
    }
}
