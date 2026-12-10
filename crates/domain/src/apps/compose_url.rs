//! Links to Compose files, and which addresses Lar may download from.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::DomainError;

/// An `https` link to a Compose file. Only the shape is checked here; the
/// adapter also refuses hosts that resolve to private addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeUrl(String);

impl ComposeUrl {
    /// Longest link accepted.
    pub const MAX_LEN: usize = 2048;

    /// Accepts `https://host/...` without credentials, spaces or control characters.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let raw = raw.trim();
        let rest = raw.strip_prefix("https://").ok_or_else(|| {
            DomainError::invalid("compose_url_not_https", "the link must start with https://")
        })?;
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let bad_chars = raw.chars().any(|c| c.is_whitespace() || c.is_control());
        if authority.is_empty() || authority.contains('@') || bad_chars || raw.len() > Self::MAX_LEN {
            return Err(DomainError::invalid(
                "compose_url_invalid",
                "the link is not a valid https link",
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    /// The link as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ComposeUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether `ip` is a public internet address. Loopback, private, link-local,
/// shared (CGNAT), multicast, documentation and unspecified ranges are not:
/// downloading from them would let a request reach the home network (SSRF).
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_public_v4(v4),
            None => is_public_v6(v6),
        },
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && (64..128).contains(&b))
        || (a == 198 && (b == 18 || b == 19))
        || a >= 240)
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
        || first == 0x2001 && ip.segments()[1] == 0x0db8
        || first == 0x0064
        || first == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_https_links_only() {
        assert!(ComposeUrl::parse("https://raw.githubusercontent.com/a/b/main/compose.yml").is_ok());
        for bad in [
            "http://example.com/c.yml",
            "file:///etc/passwd",
            "https://",
            "https://user:pw@example.com/c.yml",
            "https://exa mple.com/c.yml",
            "ftp://example.com",
        ] {
            assert!(ComposeUrl::parse(bad).is_err(), "{bad}");
        }
        assert!(ComposeUrl::parse(&format!("https://a.com/{}", "x".repeat(2048))).is_err());
    }

    #[test]
    fn only_public_addresses_pass() {
        for public in ["1.1.1.1", "140.82.112.3", "2606:4700::1111"] {
            assert!(is_public_ip(public.parse().unwrap()), "{public}");
        }
        for private in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.5.4",
            "192.168.1.10",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fd00::1",
            "fe80::1",
            "::ffff:192.168.1.1",
            "::ffff:127.0.0.1",
            "198.18.0.1",
            "64:ff9b::7f00:1",
            "::7f00:1",
        ] {
            assert!(!is_public_ip(private.parse().unwrap()), "{private}");
        }
    }
}
