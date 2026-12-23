//! The digest shared by session storage and the application entry exchange.

use std::fmt;

use sha2::{Digest, Sha256};

use super::SessionToken;

/// The SHA-256 digest of an unpredictable 32-byte token.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionDigest([u8; 32]);

impl SessionDigest {
    /// Hashes a token so its original value need not be kept after issue.
    pub fn of(token: &SessionToken) -> Self {
        Self(Sha256::digest(token.as_bytes()).into())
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
