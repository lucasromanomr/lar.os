//! The shared key between the server and the authenticator app.

use data_encoding::BASE32_NOPAD;

/// Fewest bytes accepted for a secret (RFC 4226 asks for at least 128 bits).
pub const MIN_BYTES: usize = 16;

/// Why a secret was refused.
#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    /// Fewer than [`MIN_BYTES`] bytes.
    #[error("a TOTP secret needs at least {MIN_BYTES} bytes")]
    TooShort,
    /// Not valid base32.
    #[error("a TOTP secret must be base32")]
    NotBase32,
}

/// A TOTP key. `Debug` hides the bytes so a secret never lands in a log by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Vec<u8>);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl Secret {
    /// A secret from raw key bytes, usually fresh random ones.
    ///
    /// # Errors
    /// [`SecretError::TooShort`] under [`MIN_BYTES`].
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, SecretError> {
        if bytes.len() < MIN_BYTES {
            return Err(SecretError::TooShort);
        }
        Ok(Self(bytes))
    }

    /// A secret from its base32 text; case, spaces and `=` padding are ignored.
    ///
    /// # Errors
    /// [`SecretError::NotBase32`] or [`SecretError::TooShort`].
    pub fn from_base32(text: &str) -> Result<Self, SecretError> {
        let clean: String = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '=')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let bytes = BASE32_NOPAD
            .decode(clean.as_bytes())
            .map_err(|_| SecretError::NotBase32)?;
        Self::from_bytes(bytes)
    }

    /// Unpadded upper-case base32, the form authenticator apps expect.
    #[must_use]
    pub fn to_base32(&self) -> String {
        BASE32_NOPAD.encode(&self.0)
    }

    /// The raw key bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base32_round_trips_and_forgives_formatting() {
        let secret = Secret::from_bytes(b"12345678901234567890".to_vec()).unwrap();
        let text = secret.to_base32();
        assert_eq!(text, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        let messy = "gezd gnbv gy3t qojq gezd gnbv gy3t qojq====";
        assert_eq!(Secret::from_base32(messy).unwrap(), secret);
    }

    #[test]
    fn refuses_short_or_invalid_secrets() {
        assert!(matches!(
            Secret::from_bytes(vec![1; 10]),
            Err(SecretError::TooShort)
        ));
        assert!(matches!(
            Secret::from_base32("not base32!"),
            Err(SecretError::NotBase32)
        ));
    }

    #[test]
    fn debug_hides_the_key() {
        let secret = Secret::from_bytes(vec![7; 20]).unwrap();
        assert_eq!(format!("{secret:?}"), "Secret(..)");
    }
}
