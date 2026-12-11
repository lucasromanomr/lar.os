//! App secrets from the operating system's secure random source.

use std::fmt::Write;

use lar_domain::DomainError;
use lar_domain::apps::SecretSource;

/// Adapter: [`SecretSource`] over `getrandom`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsSecretSource;

impl SecretSource for OsSecretSource {
    fn new_secret(&self) -> Result<String, DomainError> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| DomainError::external("random source", e))?;
        Ok(bytes.iter().fold(String::with_capacity(64), |mut hex, b| {
            // Writing to a String cannot fail.
            let _ = write!(hex, "{b:02x}");
            hex
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_different_hex_secrets() {
        let a = OsSecretSource.new_secret().unwrap();
        let b = OsSecretSource.new_secret().unwrap();
        assert_eq!(a.len(), 64);
        assert!(
            a.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_ne!(a, b);
    }
}
