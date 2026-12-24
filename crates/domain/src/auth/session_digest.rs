//! The digest shared by session storage and the application entry exchange.

use std::fmt;

use sha2::{Digest, Sha256};

use super::{SessionReach, SessionToken};

/// The SHA-256 digest of an unpredictable 32-byte token.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionDigest([u8; 32]);

impl SessionDigest {
    /// Hashes a token so its original value need not be kept after issue. The same bytes
    /// presented at home and on the public address give unrelated digests.
    pub fn of(token: &SessionToken) -> Self {
        let mut hash = Sha256::new();
        if token.reach() == SessionReach::Internet {
            hash.update(b"internet session:");
        }
        hash.update(token.as_bytes());
        Self(hash.finalize().into())
    }

    /// Wraps a decoded digest received by the app-entry endpoint.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Bytes for a storage key or the state digest sent to LarOS.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for SessionDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionDigest(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_means_another_session_on_the_public_address() {
        let home = SessionToken::from_bytes([7; 32]);
        let internet = home.clone().reaching(SessionReach::Internet);
        assert_ne!(SessionDigest::of(&home), SessionDigest::of(&internet));
        // Sessions stored before this split keep working at home.
        assert_eq!(
            SessionDigest::of(&home).as_bytes()[..],
            Sha256::digest([7; 32])[..]
        );
    }
}
