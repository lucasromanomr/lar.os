use std::fmt;
use std::time::SystemTime;

use crate::DomainError;

/// What a pending network change did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    ConnectWifi,
    DisconnectWifi,
    ForgetWifi,
    WifiOn,
    WifiOff,
    SetPrimary,
}

/// The secret a browser presents to keep a network change: 32 random bytes,
/// shown as 64 hex digits. Never logged.
#[derive(Clone)]
pub struct ChangeToken([u8; 32]);

impl ChangeToken {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn parse_hex(raw: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::Invalid("malformed change token".into());
        if raw.len() != 64 {
            return Err(invalid());
        }
        let mut bytes = [0u8; 32];
        for (byte, pair) in bytes.iter_mut().zip(raw.as_bytes().as_chunks::<2>().0) {
            let pair = std::str::from_utf8(pair.as_slice()).map_err(|_| invalid())?;
            *byte = u8::from_str_radix(pair, 16).map_err(|_| invalid())?;
        }
        Ok(Self(bytes))
    }

    pub fn to_hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Equality that takes the same time whatever the bytes are, so a guesser
    /// learns nothing from response times.
    pub fn matches(&self, other: &ChangeToken) -> bool {
        self.0
            .iter()
            .zip(other.0.iter())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
    }
}

impl fmt::Debug for ChangeToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ChangeToken(***)")
    }
}

/// Opaque handle of a network-manager restore point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint(pub String);

/// A change applied but not yet confirmed: rolled back by itself at `expires_at`.
#[derive(Debug, Clone)]
pub struct PendingChange {
    pub token: ChangeToken,
    pub kind: ChangeKind,
    pub expires_at: SystemTime,
    /// Time left to confirm, measured on the same clock as `expires_at`.
    pub expires_in: std::time::Duration,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let mut bytes = [0u8; 32];
        bytes[0] = 0xab;
        bytes[31] = 0x01;
        let token = ChangeToken::from_bytes(bytes);
        let hex = token.to_hex();
        assert_eq!(hex.len(), 64);
        assert!(hex.starts_with("ab00"));
        assert!(ChangeToken::parse_hex(&hex).unwrap().matches(&token));
        assert!(
            ChangeToken::parse_hex(&hex.to_uppercase())
                .unwrap()
                .matches(&token)
        );
    }

    #[test]
    fn rejects_malformed() {
        for bad in ["", "abc", &"g".repeat(64), &"é".repeat(32), &"0".repeat(66)] {
            assert!(ChangeToken::parse_hex(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn matches_only_same_bytes() {
        let a = ChangeToken::from_bytes([1; 32]);
        let mut other = [1; 32];
        other[31] = 2;
        assert!(a.matches(&ChangeToken::from_bytes([1; 32])));
        assert!(!a.matches(&ChangeToken::from_bytes(other)));
    }

    #[test]
    fn debug_hides_token() {
        let t = ChangeToken::from_bytes([0xcd; 32]);
        assert!(!format!("{t:?}").contains("cd"));
    }
}
