use std::fmt;
use std::net::IpAddr;

use crate::DomainError;

/// Where a route sends its traffic: `http://<host>:<port>` on this machine or the
/// home network. Never an outside name, so the gateway cannot become an open proxy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upstream {
    host: String,
    port: u16,
}

impl Upstream {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::Invalid("target must look like http://127.0.0.1:8096".into());
        let rest = raw.trim().strip_prefix("http://").ok_or_else(invalid)?;
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        let (host, port) = rest.rsplit_once(':').ok_or_else(invalid)?;
        let port: u16 = port.parse().map_err(|_| invalid())?;
        if port == 0 {
            return Err(invalid());
        }
        let bare = host
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .unwrap_or(host);
        let allowed =
            bare.eq_ignore_ascii_case("localhost") || bare.parse::<IpAddr>().is_ok_and(|ip| is_local(&ip));
        if !allowed {
            return Err(DomainError::Invalid(
                "target must be this server (127.0.0.1, localhost) or a private address on the home network"
                    .into(),
            ));
        }
        Ok(Self {
            host: host.to_ascii_lowercase(),
            port,
        })
    }

    /// `host:port`, ready for a TCP connect or an HTTP authority.
    pub fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// Loopback or a private range: 10/8, 172.16/12, 192.168/16, fc00::/7.
fn is_local(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private(),
        IpAddr::V6(v6) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

impl fmt::Display for Upstream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "http://{}", self.authority())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn accepts_local_targets() {
        for ok in [
            "http://127.0.0.1:8096",
            "http://localhost:3000/",
            "http://192.168.0.20:80",
            "http://10.1.2.3:9000",
            "http://172.17.0.2:8080",
            "http://[::1]:8080",
            "http://[fd00::1]:80",
        ] {
            assert!(Upstream::parse(ok).is_ok(), "{ok}");
        }
        assert_eq!(
            Upstream::parse("http://LOCALHOST:3000").unwrap().to_string(),
            "http://localhost:3000"
        );
    }

    #[test]
    fn rejects_outside_or_malformed_targets() {
        for bad in [
            "https://127.0.0.1:443",
            "http://example.com:80",
            "http://8.8.8.8:53",
            "http://127.0.0.1",
            "http://127.0.0.1:0",
            "http://127.0.0.1:99999",
            "127.0.0.1:80",
            "http://127.0.0.1:80/path",
            "http://user@127.0.0.1:80",
            "http://[2001:db8::1]:80",
        ] {
            assert!(Upstream::parse(bad).is_err(), "{bad}");
        }
    }
}
