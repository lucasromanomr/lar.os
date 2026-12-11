//! The authenticator key of one user.

/// A TOTP key as unpadded base32 text, the form shown to the user and kept in the database.
/// `Debug` hides it so it never reaches a log.
#[derive(Clone, PartialEq, Eq)]
pub struct TotpSecret(String);

impl TotpSecret {
    /// Wraps base32 text produced by [`super::OneTimeCodes::new_secret`] or read from storage.
    #[must_use]
    pub fn new(base32: String) -> Self {
        Self(base32)
    }

    /// The base32 text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for TotpSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TotpSecret(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_the_key() {
        let secret = TotpSecret::new("GEZDGNBVGY3TQOJQ".into());
        assert_eq!(format!("{secret:?}"), "TotpSecret(..)");
        assert_eq!(secret.as_str(), "GEZDGNBVGY3TQOJQ");
    }
}
