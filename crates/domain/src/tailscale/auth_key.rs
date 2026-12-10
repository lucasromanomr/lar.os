//! A Tailscale auth key, used once to sign in without a browser.

use std::fmt;

use crate::DomainError;

/// A `tskey-auth-…` key. `Debug` never prints it and LarOS never stores it.
#[derive(Clone, PartialEq, Eq)]
pub struct AuthKey(String);

impl AuthKey {
    /// Accepts `tskey-` keys of a sane length made of letters, digits, `-` and `_`.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let raw = raw.trim();
        let shape_ok = raw.starts_with("tskey-")
            && (16..=200).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !shape_ok {
            return Err(DomainError::Invalid("not a Tailscale auth key".into()));
        }
        Ok(Self(raw.to_owned()))
    }

    /// The key itself, only for handing it to the client.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AuthKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AuthKey(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_and_redaction() {
        let key = AuthKey::parse(" tskey-auth-k123-ABCdef456 ").unwrap();
        assert_eq!(key.expose(), "tskey-auth-k123-ABCdef456");
        assert!(!format!("{key:?}").contains("k123"));
        for bad in [
            "",
            "tskey-",
            "auth-k123-ABCdef456xyz",
            "tskey-auth-k1 --ssh",
            "tskey-auth-$(reboot)",
        ] {
            assert!(AuthKey::parse(bad).is_err(), "{bad}");
        }
    }
}
