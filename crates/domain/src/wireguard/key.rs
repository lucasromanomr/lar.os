//! WireGuard keys: 32 bytes written in standard base64.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::DomainError;

/// A public key, safe to show and log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PublicKey([u8; 32]);

/// A private or preshared key. Its `Debug` never shows the bytes, so it
/// cannot leak into a log by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretKey([u8; 32]);

/// A private key with the public key that belongs to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPair {
    pub private: SecretKey,
    pub public: PublicKey,
}

fn decode(text: &str) -> Result<[u8; 32], DomainError> {
    let bytes = STANDARD
        .decode(text.trim())
        .map_err(|_| DomainError::Invalid("not a WireGuard key".into()))?;
    bytes
        .try_into()
        .map_err(|_| DomainError::Invalid("a WireGuard key has 32 bytes".into()))
}

impl PublicKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Reads the base64 form `wg` prints.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        decode(text).map(Self)
    }

    /// The base64 form used in configuration files.
    pub fn to_base64(&self) -> String {
        STANDARD.encode(self.0)
    }
}

impl SecretKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Reads the base64 form stored in the database.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        decode(text).map(Self)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The base64 form; only for configuration files and the database.
    pub fn expose_base64(&self) -> String {
        STANDARD.encode(self.0)
    }
}

impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretKey(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_base64_and_hides_secrets() {
        let text = STANDARD.encode([7u8; 32]);
        assert_eq!(PublicKey::parse(&text).unwrap().to_base64(), text);
        let secret = SecretKey::parse(&text).unwrap();
        assert_eq!(secret.expose_base64(), text);
        assert_eq!(format!("{secret:?}"), "SecretKey(..)");
        assert!(PublicKey::parse("short").is_err());
        assert!(PublicKey::parse(&STANDARD.encode([1u8; 16])).is_err());
    }
}
