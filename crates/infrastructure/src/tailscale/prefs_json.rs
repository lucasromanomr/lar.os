//! Reads the options the client runs with from `tailscale debug prefs`.
//!
//! The client strips its private keys from this output; only the fields
//! below are read and nothing of it is logged.

use lar_domain::DomainError;
use lar_domain::tailscale::{DeviceName, UpOptions};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Prefs {
    #[serde(default, rename = "RunSSH")]
    run_ssh: bool,
    #[serde(default)]
    hostname: String,
    #[serde(default)]
    advertise_routes: Option<Vec<String>>,
}

/// The default routes Tailscale advertises for an exit node.
const EXIT_ROUTES: [&str; 2] = ["0.0.0.0/0", "::/0"];

/// `UpOptions` (without a key) from the prefs JSON. A name LarOS would not
/// accept is left out, like any other client default.
pub(super) fn parse_prefs(json: &[u8]) -> Result<UpOptions, DomainError> {
    let prefs: Prefs =
        serde_json::from_slice(json).map_err(|e| DomainError::external("tailscale prefs", e))?;
    let routes = prefs.advertise_routes.unwrap_or_default();
    Ok(UpOptions {
        auth_key: None,
        hostname: DeviceName::parse(&prefs.hostname).ok(),
        ssh: prefs.run_ssh,
        exit_node: routes.iter().any(|r| EXIT_ROUTES.contains(&r.as_str())),
        advertise_lan: routes.iter().any(|r| !EXIT_ROUTES.contains(&r.as_str())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_name_ssh_and_routes() {
        let json = br#"{"ControlURL":"https://controlplane.tailscale.com","RunSSH":true,"WantRunning":false,
            "Hostname":"Lar-Pi","AdvertiseRoutes":["192.168.8.0/24","0.0.0.0/0","::/0"],"Persist":null}"#;
        let o = parse_prefs(json).unwrap();
        assert_eq!(o.hostname.unwrap().as_str(), "lar-pi");
        assert!(o.ssh && o.exit_node && o.advertise_lan);
        assert!(o.auth_key.is_none());
    }

    #[test]
    fn defaults_when_nothing_is_set() {
        let o = parse_prefs(br#"{"Hostname":"","AdvertiseRoutes":null}"#).unwrap();
        assert_eq!(o, UpOptions::default());
        let only_exit = parse_prefs(br#"{"AdvertiseRoutes":["0.0.0.0/0","::/0"]}"#).unwrap();
        assert!(only_exit.exit_node && !only_exit.advertise_lan);
        assert!(parse_prefs(b"not json").is_err());
    }
}
