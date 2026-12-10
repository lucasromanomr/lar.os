use std::fmt;

use crate::DomainError;

/// A network card's own (unicast) hardware address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MacAddress([u8; 6]);

impl MacAddress {
    /// Accepts six hex pairs separated by `:` or `-`, or with no separator at all.
    /// Rejects the all-zero address and group (multicast or broadcast) addresses.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::Invalid(format!("{raw:?} is not a valid MAC address"));
        let raw = raw.trim();
        let hex: String = match raw.len() {
            17 => {
                let sep = raw.as_bytes()[2];
                if sep != b':' && sep != b'-' {
                    return Err(invalid());
                }
                let parts: Vec<&str> = raw.split(char::from(sep)).collect();
                if parts.len() != 6 || parts.iter().any(|p| p.len() != 2) {
                    return Err(invalid());
                }
                parts.concat()
            }
            12 => raw.to_owned(),
            _ => return Err(invalid()),
        };
        let mut bytes = [0u8; 6];
        for (i, byte) in bytes.iter_mut().enumerate() {
            let pair = hex.get(i * 2..i * 2 + 2).ok_or_else(invalid)?;
            if !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(invalid());
            }
            *byte = u8::from_str_radix(pair, 16).map_err(|_| invalid())?;
        }
        Self::from_bytes(bytes).map_err(|_| invalid())
    }

    /// Wraps raw bytes, with the same unicast rule as `parse`.
    pub fn from_bytes(bytes: [u8; 6]) -> Result<Self, DomainError> {
        if bytes == [0; 6] {
            return Err(DomainError::Invalid(
                "the all-zero MAC address cannot be woken".into(),
            ));
        }
        // The lowest bit of the first byte marks group addresses (multicast, broadcast).
        if bytes[0] & 1 == 1 {
            return Err(DomainError::Invalid(
                "a multicast or broadcast MAC address cannot be woken".into(),
            ));
        }
        Ok(Self(bytes))
    }

    /// The six address bytes.
    pub fn octets(&self) -> [u8; 6] {
        self.0
    }
}

impl fmt::Display for MacAddress {
    /// Uppercase pairs separated by `:`, such as `AA:BB:CC:00:11:22`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d, e, g] = self.0;
        write!(f, "{a:02X}:{b:02X}:{c:02X}:{d:02X}:{e:02X}:{g:02X}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_common_spellings() {
        for raw in [
            "aa:bb:cc:00:11:22",
            "AA-BB-CC-00-11-22",
            "aabbcc001122",
            " AA:bb:CC:00:11:22 ",
        ] {
            let mac = MacAddress::parse(raw).unwrap_or_else(|e| panic!("{raw}: {e}"));
            assert_eq!(mac.to_string(), "AA:BB:CC:00:11:22");
            assert_eq!(mac.octets(), [0xAA, 0xBB, 0xCC, 0x00, 0x11, 0x22]);
        }
    }

    #[test]
    fn rejects_bad_shapes() {
        for raw in [
            "",
            "aa:bb:cc:00:11",
            "aa:bb:cc:00:11:22:33",
            "aa:bb-cc:00:11:22",
            "aa:bb:cc:00:11:2g",
            "aabbcc00112",
            "+a:bb:cc:00:11:22",
            "aa::bcc:00:11:22",
            "ａa:bb:cc:00:11:22",
        ] {
            assert!(MacAddress::parse(raw).is_err(), "{raw:?}");
        }
    }

    #[test]
    fn rejects_zero_broadcast_and_multicast() {
        for raw in ["00:00:00:00:00:00", "FF:FF:FF:FF:FF:FF", "01:00:5E:00:00:01"] {
            assert!(MacAddress::parse(raw).is_err(), "{raw}");
        }
    }
}
