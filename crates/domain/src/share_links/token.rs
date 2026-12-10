use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// A 32-byte secret: the token in a share URL, or an unlock grant in a cookie.
/// Written as base64url without padding (43 characters). Never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct ShareToken([u8; 32]);

impl ShareToken {
    /// Wraps raw random bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The raw bytes, for hashing.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Reads the text form; anything else (wrong length, bad alphabet) is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() != 43 {
            return None;
        }
        let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
        Some(Self(bytes.try_into().ok()?))
    }

    /// The text form used in URLs and cookies.
    pub fn to_text(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }
}

impl fmt::Debug for ShareToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ShareToken(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_text() {
        let token = ShareToken::from_bytes([7; 32]);
        let text = token.to_text();
        assert_eq!(text.len(), 43);
        assert_eq!(ShareToken::parse(&text), Some(token));
    }

    #[test]
    fn rejects_anything_else() {
        let good = ShareToken::from_bytes([7; 32]).to_text();
        for bad in [
            "",
            "abc",
            &format!("{good}A"),
            &good.replace('B', "+"),
            &format!("{}=", &good[..42]),
        ] {
            assert_eq!(ShareToken::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn debug_hides_the_secret() {
        let token = ShareToken::from_bytes([7; 32]);
        assert!(!format!("{token:?}").contains(&token.to_text()));
    }
}
