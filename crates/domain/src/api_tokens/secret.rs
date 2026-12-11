use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// The secret part of a token: 32 random bytes, written as `lar_` + base64url. Shown to the
/// person once, when the token is made; only its SHA-256 is stored. Never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiTokenSecret([u8; 32]);

impl ApiTokenSecret {
    /// What every token starts with, so people and secret scanners can tell it apart.
    pub const PREFIX: &'static str = "lar_";

    /// Wraps fresh random bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Reads the text form; anything else (another prefix, bad length) is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let body = text.strip_prefix(Self::PREFIX)?;
        let bytes = URL_SAFE_NO_PAD.decode(body).ok()?;
        Some(Self(bytes.try_into().ok()?))
    }

    /// The text form handed to the person, the only time it is shown.
    pub fn reveal(&self) -> String {
        format!("{}{}", Self::PREFIX, URL_SAFE_NO_PAD.encode(self.0))
    }

    /// The last characters of the text form, kept to tell tokens apart in a list.
    pub fn hint(&self) -> String {
        let text = self.reveal();
        text[text.len() - 4..].to_owned()
    }

    /// SHA-256 of the bytes: the stored form, enough to find the token, useless to forge it.
    pub fn digest(&self) -> [u8; 32] {
        Sha256::digest(self.0).into()
    }
}

impl fmt::Debug for ApiTokenSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiTokenSecret(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_form_round_trips_and_hides_in_debug() {
        let secret = ApiTokenSecret::from_bytes([7; 32]);
        let text = secret.reveal();
        assert!(text.starts_with("lar_"));
        assert_eq!(ApiTokenSecret::parse(&text), Some(secret.clone()));
        assert!(text.ends_with(&secret.hint()));
        assert_eq!(format!("{secret:?}"), "ApiTokenSecret(***)");
    }

    #[test]
    fn rejects_other_text() {
        assert_eq!(ApiTokenSecret::parse("Bearer x"), None);
        assert_eq!(ApiTokenSecret::parse("lar_short"), None);
        assert_eq!(ApiTokenSecret::parse("gh_AAAA"), None);
    }
}
