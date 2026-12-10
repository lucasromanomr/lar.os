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
        let host = authority.rsplit_once(':').map_or(authority, |(host, _port)| host);
        if host.is_empty() || host.trim_matches(['[', ']']).is_empty() {
            return Err(DomainError::Invalid("the address has no host".into()));
        }
        Ok(Self(format!("{scheme}://{rest}")))
    }

    /// The address as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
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
