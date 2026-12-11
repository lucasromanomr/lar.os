//! A device (peer) that may connect to the server.

use std::net::Ipv4Addr;

use time::OffsetDateTime;

use super::{KeyPair, SecretKey};
use crate::DomainError;

/// Database id of a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WgClientId(pub i64);

/// A device's name: 1 to 32 characters, no control characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientName(String);

impl ClientName {
    pub fn new(text: &str) -> Result<Self, DomainError> {
        let name = text.trim();
        if name.is_empty() || name.chars().count() > 32 || name.chars().any(char::is_control) {
            return Err(DomainError::invalid(
                "wireguard_client_name",
                "a device name has 1 to 32 characters",
            ));
        }
        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A file name the WireGuard apps accept as a tunnel name: at most 15
    /// characters from `[A-Za-z0-9_=+.-]`.
    pub fn file_stem(&self) -> String {
        let stem: String = self
            .0
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "_=+.-".contains(c) {
                    c
                } else {
                    '-'
                }
            })
            .take(15)
            .collect();
        let stem = stem.trim_matches('-');
        if stem.is_empty() {
            "laros".into()
        } else {
            stem.to_owned()
        }
    }
}

/// A device and its keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WgClient {
    pub id: WgClientId,
    pub name: ClientName,
    /// Its single address in the tunnel.
    pub address: Ipv4Addr,
    pub keys: KeyPair,
    pub preshared: SecretKey,
    /// Off keeps the device in the list but out of the server's peers.
    pub enabled: bool,
    pub created_at: OffsetDateTime,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_names_and_builds_file_names() {
        assert!(ClientName::new("  ").is_err());
        assert!(ClientName::new(&"x".repeat(33)).is_err());
        assert!(ClientName::new("a\nb").is_err());
        assert_eq!(
            ClientName::new("iPhone do Lucas").unwrap().file_stem(),
            "iPhone-do-Lucas"
        );
        assert_eq!(
            ClientName::new("Notebook da família").unwrap().file_stem(),
            "Notebook-da-fam"
        );
        assert_eq!(ClientName::new("☕").unwrap().file_stem(), "laros");
    }
}
