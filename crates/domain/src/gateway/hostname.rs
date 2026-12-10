use std::fmt;

use crate::DomainError;

/// A fully qualified host name a route answers to, e.g. `jellyfin.casa.example.com`.
/// Stored lowercase, without port or trailing dot. No wildcards, no IP addresses.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hostname(String);

impl Hostname {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let name = raw.trim().trim_end_matches('.').to_ascii_lowercase();
        let invalid = |why: &str| DomainError::Invalid(format!("host name {why}"));
        if name.is_empty() || name.len() > 253 {
            return Err(invalid("must have 1 to 253 characters"));
        }
        let labels: Vec<&str> = name.split('.').collect();
        if labels.len() < 2 {
            return Err(invalid("needs at least two parts, like app.example.com"));
        }
        for label in &labels {
            let ok_len = (1..=63).contains(&label.len());
            let ok_chars = label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if !ok_len || !ok_chars || label.starts_with('-') || label.ends_with('-') {
                return Err(invalid("may only use letters, digits and inner hyphens"));
            }
        }
        // All-numeric last label means an IP address, which routes never match by name.
        if labels
            .last()
            .is_some_and(|l| l.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(invalid("must be a name, not an IP address"));
        }
        Ok(Self(name))
    }

    /// The host a request asked for (`Host` header or `:authority`), normalised the
    /// same way. `None` when it is not a valid route name (IP, `localhost`, garbage).
    pub fn from_request_host(host: &str) -> Option<Self> {
        let without_port = match host.rsplit_once(':') {
            // `[::1]:80` and bare IPv6 never name a route.
            _ if host.starts_with('[') => return None,
            Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
            Some(_) => return None,
            None => host,
        };
        Self::parse(without_port).ok()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Hostname {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn normalises_case_and_trailing_dot() {
        assert_eq!(
            Hostname::parse(" Jellyfin.Casa.Example.COM. ").unwrap().as_str(),
            "jellyfin.casa.example.com"
        );
    }

    #[test]
    fn rejects_bad_names() {
        for bad in [
            "",
            "localhost",
            "*.example.com",
            "a..b",
            "-a.com",
            "a-.com",
            "a_b.com",
            "a.com:80",
            "192.168.0.1",
            "exa mple.com",
            &format!("{}.com", "a".repeat(64)),
        ] {
            assert!(Hostname::parse(bad).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn accepts_long_but_valid_names() {
        let label = "a".repeat(63);
        assert!(Hostname::parse(&format!("{label}.{label}.{label}.com")).is_ok());
        assert!(Hostname::parse("x1-y.casa.example.com").is_ok());
    }

    #[test]
    fn request_host_drops_the_port() {
        assert_eq!(
            Hostname::from_request_host("App.Example.com:8443")
                .unwrap()
                .as_str(),
            "app.example.com"
        );
        assert_eq!(
            Hostname::from_request_host("app.example.com").unwrap().as_str(),
            "app.example.com"
        );
        assert!(Hostname::from_request_host("192.168.0.5:3000").is_none());
        assert!(Hostname::from_request_host("[::1]:80").is_none());
        assert!(Hostname::from_request_host("localhost:3000").is_none());
        assert!(Hostname::from_request_host("app.example.com:x").is_none());
    }
}
