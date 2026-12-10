use std::fmt;

use crate::DomainError;

/// A Wi-Fi network name: 1 to 32 raw bytes, not necessarily UTF-8.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Ssid(Vec<u8>);

impl Ssid {
    pub const MAX_BYTES: usize = 32;

    /// From text typed by the user.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        Self::from_bytes(raw.as_bytes().to_vec())
    }

    /// From the bytes a radio reported.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, DomainError> {
        if bytes.is_empty() || bytes.len() > Self::MAX_BYTES {
            return Err(DomainError::Invalid(format!(
                "network name must have 1 to {} bytes",
                Self::MAX_BYTES
            )));
        }
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Readable form; bytes that are not UTF-8 become `�`.
    pub fn to_display(&self) -> String {
        String::from_utf8_lossy(&self.0).into_owned()
    }
}

impl fmt::Debug for Ssid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ssid({:?})", self.to_display())
    }
}

/// A WPA secret: an 8 to 63 character printable-ASCII passphrase or a 64-digit
/// hex key. Never printed and never sent back to a client.
#[derive(Clone)]
pub struct WifiPassword(String);

impl WifiPassword {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let passphrase = (8..=63).contains(&raw.len()) && raw.bytes().all(|b| (0x20..=0x7e).contains(&b));
        let hex_key = raw.len() == 64 && raw.bytes().all(|b| b.is_ascii_hexdigit());
        if !passphrase && !hex_key {
            return Err(DomainError::Invalid(
                "Wi-Fi password must have 8 to 63 printable ASCII characters, or be 64 hex digits".into(),
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for WifiPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WifiPassword(***)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiSecurity {
    Open,
    Wep,
    /// WPA or WPA2 with a shared password.
    WpaPersonal,
    /// WPA3 with a shared password (SAE).
    Wpa3Personal,
    /// 802.1X: needs per-user credentials.
    Enterprise,
}

impl WifiSecurity {
    pub fn needs_password(self) -> bool {
        self != Self::Open
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiBand {
    Ghz2_4,
    Ghz5,
    Ghz6,
    Other,
}

impl WifiBand {
    pub fn from_mhz(mhz: u32) -> Self {
        match mhz {
            2400..=2500 => Self::Ghz2_4,
            // 5.9 GHz channels end at 5925; 6 GHz starts at 5925 (channel 2 is 5935).
            4900..=5924 => Self::Ghz5,
            5925..=7125 => Self::Ghz6,
            _ => Self::Other,
        }
    }
}

/// One access point the radio can see.
#[derive(Debug, Clone, PartialEq)]
pub struct WifiNetwork {
    pub ssid: Ssid,
    pub signal_percent: u8,
    pub security: WifiSecurity,
    pub frequency_mhz: u32,
    pub band: WifiBand,
    /// A saved profile exists for this network.
    pub known: bool,
    /// The Wi-Fi device is connected to it right now.
    pub in_use: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssid_length_in_bytes() {
        assert!(Ssid::parse("").is_err());
        assert!(Ssid::parse(&"a".repeat(32)).is_ok());
        assert!(Ssid::parse(&"a".repeat(33)).is_err());
        // 11 three-byte characters = 33 bytes.
        assert!(Ssid::parse(&"€".repeat(11)).is_err());
        assert_eq!(
            Ssid::from_bytes(vec![0xff, b'a']).unwrap().to_display(),
            "\u{fffd}a"
        );
    }

    #[test]
    fn password_rules() {
        assert!(WifiPassword::parse("1234567").is_err());
        assert!(WifiPassword::parse("12345678").is_ok());
        assert!(WifiPassword::parse(&"x".repeat(63)).is_ok());
        assert!(WifiPassword::parse(&"x".repeat(64)).is_err());
        // 64 characters that are not all hex: too long for a passphrase, not a key.
        assert!(WifiPassword::parse(&format!("{}g", "aB3".repeat(21))).is_err());
        assert!(WifiPassword::parse(&"0123456789abcdef".repeat(4)).is_ok());
        assert!(WifiPassword::parse("senha\tsecreta").is_err());
        assert!(WifiPassword::parse("çççççççç").is_err());
    }

    #[test]
    fn password_debug_is_redacted() {
        let p = WifiPassword::parse("hunter2hunter2").unwrap();
        assert!(!format!("{p:?}").contains("hunter2"));
    }

    #[test]
    fn bands() {
        assert_eq!(WifiBand::from_mhz(2437), WifiBand::Ghz2_4);
        assert_eq!(WifiBand::from_mhz(5180), WifiBand::Ghz5);
        assert_eq!(WifiBand::from_mhz(5935), WifiBand::Ghz6);
        assert_eq!(WifiBand::from_mhz(60_480), WifiBand::Other);
    }
}
