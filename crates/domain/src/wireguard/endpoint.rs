//! The address devices dial to reach the server: a host name or an IP.

use std::fmt;
use std::net::IpAddr;

use crate::DomainError;

/// A host name (`casa.example.com`) or an IP address, without a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Endpoint {
    Name(String),
    Ip(IpAddr),
}

impl Endpoint {
    /// Accepts an IP or a DNS name made of letters, digits, `-` and dots.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        let text = text.trim().trim_start_matches('[').trim_end_matches(']');
        if let Ok(ip) = text.parse::<IpAddr>() {
            return Ok(Self::Ip(ip));
        }
        let name = text.trim_end_matches('.').to_ascii_lowercase();
        let label_ok = |l: &str| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        };
        if name.is_empty() || name.len() > 253 || !name.split('.').all(label_ok) {
            return Err(DomainError::invalid(
                "wireguard_bad_endpoint",
                "the server address must be a domain name or an IP address",
            ));
        }
        Ok(Self::Name(name))
    }

    /// `host:port` as a configuration file wants it (IPv6 in brackets).
    pub fn with_port(&self, port: u16) -> String {
        match self {
            Self::Ip(IpAddr::V6(ip)) => format!("[{ip}]:{port}"),
            other => format!("{other}:{port}"),
        }
    }
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(name) => f.write_str(name),
            Self::Ip(ip) => write!(f, "{ip}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_names_and_ips() {
        assert_eq!(
            Endpoint::parse(" Casa.Example.com. ").unwrap().with_port(51820),
            "casa.example.com:51820"
        );
        assert_eq!(
            Endpoint::parse("203.0.113.9").unwrap().with_port(1),
            "203.0.113.9:1"
        );
        assert_eq!(
            Endpoint::parse("[2001:db8::1]").unwrap().with_port(2),
            "[2001:db8::1]:2"
        );
    }

    #[test]
    fn refuses_anything_else() {
        for bad in ["", "a b", "-x.com", "x.com:51820", "x..com", "http://x.com"] {
            assert!(Endpoint::parse(bad).is_err(), "{bad}");
        }
    }
}
