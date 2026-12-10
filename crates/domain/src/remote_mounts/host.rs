use std::fmt;

use super::check_plain;
use crate::DomainError;

/// Host name or IPv4 address of the machine that serves a share
/// (`nas.local`, `192.168.1.20`, `NAS_01`).
///
/// Only ASCII letters, digits, `.`, `-` and `_`, starting with a letter or a
/// digit: no spaces, `,`, `=`, `:` or `/`, so it can neither carry a mount
/// option nor change the meaning of `//host/share` or `host:/export`.
// shortcut: IPv6 literals are refused; home networks reach a NAS by name or IPv4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host(String);

const MAX_LEN: usize = 253;

impl Host {
    /// Validates a host name or IPv4 address.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        let s = s.trim();
        check_plain("host", s, MAX_LEN, true)?;
        let ok = s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
            && s.as_bytes()[0].is_ascii_alphanumeric();
        if ok {
            Ok(Self(s.to_owned()))
        } else {
            Err(DomainError::Invalid(
                "host must be a host name or an IPv4 address".into(),
            ))
        }
    }

    /// The validated text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_names_and_ipv4() {
        for h in ["nas", "nas.local", "192.168.1.20", "NAS_01", "my-pc.home.arpa"] {
            assert_eq!(Host::parse(h).unwrap().as_str(), h);
        }
        assert_eq!(Host::parse("  nas  ").unwrap().as_str(), "nas");
    }

    #[test]
    fn rejects_anything_that_could_inject() {
        for h in [
            "",
            "-o",
            "nas,ro",
            "nas=x",
            "nas local",
            "nas/share",
            "nas:/x",
            "fe80::1",
            ".nas",
            "na\ns",
            "nas\0",
            "//nas",
            &"a".repeat(254),
        ] {
            assert!(Host::parse(h).is_err(), "{h:?}");
        }
    }
}
