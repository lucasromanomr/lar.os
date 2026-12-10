use std::fmt;

use crate::DomainError;

/// An `http` or `https` address a link opens in a new browser tab.
///
/// Only those two schemes, so a saved link can never run script (`javascript:`)
/// or read local files (`file:`). Credentials in the address (`user:pass@host`)
/// are refused: they would sit in the database in clear text and are a common
/// way to disguise where a link really goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkUrl(String);

impl LinkUrl {
    /// Longest address, in bytes.
    pub const MAX_LEN: usize = 2048;

    /// Trims and checks an address. The scheme is stored in lower case.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let url = raw.trim();
        if url.len() > Self::MAX_LEN {
            return Err(DomainError::Invalid(format!(
                "the address is longer than {} bytes",
                Self::MAX_LEN
            )));
        }
        if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(DomainError::Invalid(
                "the address has spaces or control characters".into(),
            ));
        }
        let (scheme, rest) = url
            .split_once("://")
            .ok_or_else(|| DomainError::Invalid("the address must start with http:// or https://".into()))?;
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(DomainError::Invalid(
                "the address must start with http:// or https://".into(),
            ));
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.contains('@') {
            return Err(DomainError::Invalid(
                "the address must not hold a user name or password".into(),
            ));
        }
        check_authority(authority)?;
        Ok(Self(format!("{scheme}://{rest}")))
    }

    /// The address as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Host and optional port: `name`, `name:8080`, `[fe80::1]` or `[fe80::1]:3000`.
fn check_authority(authority: &str) -> Result<(), DomainError> {
    let no_host = || DomainError::Invalid("the address has no valid host".into());
    let (host_ok, port) = if let Some(inner) = authority.strip_prefix('[') {
        let (ip, after) = inner.split_once(']').ok_or_else(no_host)?;
        let ip_ok = ip.parse::<std::net::Ipv6Addr>().is_ok();
        let port = match after {
            "" => None,
            _ => Some(after.strip_prefix(':').ok_or_else(no_host)?),
        };
        (ip_ok, port)
    } else {
        let (host, port) = authority
            .split_once(':')
            .map_or((authority, None), |(host, port)| (host, Some(port)));
        (name_ok(host), port)
    };
    if !host_ok {
        return Err(no_host());
    }
    if let Some(port) = port {
        let valid = !port.is_empty()
            && port.len() <= 5
            && port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u16>().is_ok_and(|p| p > 0);
        if !valid {
            return Err(DomainError::Invalid(
                "the port must be a number from 1 to 65535".into(),
            ));
        }
    }
    Ok(())
}

/// A host name or IPv4 address a browser accepts. A host made only of digits and dots must be a
/// real IPv4 address (no `999.1.1.1`); `%` escapes are refused rather than decoded.
fn name_ok(host: &str) -> bool {
    if host.is_empty() || host.starts_with('.') || host.contains("..") {
        return false;
    }
    if host
        .trim_end_matches('.')
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b'.')
    {
        return host.trim_end_matches('.').parse::<std::net::Ipv4Addr>().is_ok();
    }
    host.chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

impl fmt::Display for LinkUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(raw: &str) -> String {
        LinkUrl::parse(raw)
            .map(|u| u.to_string())
            .unwrap_or_else(|e| panic!("{raw}: {e:?}"))
    }

    #[test]
    fn accepts_web_addresses_and_lowers_the_scheme() {
        assert_eq!(ok(" HTTPS://router.local/admin "), "https://router.local/admin");
        assert_eq!(ok("http://192.168.1.1:8080"), "http://192.168.1.1:8080");
        assert_eq!(ok("http://[fe80::1]:3000/?a=b#c"), "http://[fe80::1]:3000/?a=b#c");
        assert_eq!(ok("http://[::1]"), "http://[::1]");
        assert_eq!(ok("http://10.0.0.1/"), "http://10.0.0.1/");
        assert_eq!(ok("http://nas.local./"), "http://nas.local./");
        assert_eq!(ok("http://localhost:65535"), "http://localhost:65535");
        assert_eq!(
            ok("https://exemplo.com.br/página"),
            "https://exemplo.com.br/página"
        );
    }

    #[test]
    fn refuses_other_schemes_and_odd_addresses() {
        for bad in [
            "javascript:alert(1)",
            "javascript://%0aalert(1)",
            "file:///etc/passwd",
            "ftp://host",
            "router.local",
            "https://",
            "https://:8080/",
            "https://[]/",
            "https://user:pass@host/",
            "https://host/a b",
            "https://host/\nx",
            "http://router.local:abc/",
            "http://router.local:99999",
            "http://router.local:0",
            "http://router.local:",
            "http://[fe80::1/",
            "http://[nothex]/",
            "http://[fe80::1]x/",
            "http://a:1:2/",
            "https://%/",
            "https://a%20b/",
            "https://999.999.999.999/",
            "https://1.2.3/",
            "http://[:::]/",
            "http://[1:2]/",
            "https://a..b/",
        ] {
            assert!(LinkUrl::parse(bad).is_err(), "{bad}");
        }
        assert!(LinkUrl::parse(&format!("https://h/{}", "a".repeat(2048))).is_err());
    }

    #[test]
    fn an_at_sign_after_the_host_is_fine() {
        assert_eq!(ok("https://host/@me"), "https://host/@me");
    }
}
