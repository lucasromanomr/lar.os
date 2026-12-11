//! IPv4 networks written as `address/prefix`.

use std::fmt;
use std::net::Ipv4Addr;

/// An IPv4 network; the address is always the network address
/// (`10.14.0.7/24` is kept as `10.14.0.0/24`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ipv4Net {
    addr: Ipv4Addr,
    prefix: u8,
}

impl Ipv4Net {
    /// `None` when `prefix` is above 32.
    pub fn new(addr: Ipv4Addr, prefix: u8) -> Option<Self> {
        (prefix <= 32).then(|| Self {
            addr: Ipv4Addr::from(u32::from(addr) & mask(prefix)),
            prefix,
        })
    }

    /// The `/24` network `a.b.c.0/24`.
    pub fn slash24(a: u8, b: u8, c: u8) -> Self {
        Self {
            addr: Ipv4Addr::new(a, b, c, 0),
            prefix: 24,
        }
    }

    /// Reads `a.b.c.d/n`.
    pub fn parse(text: &str) -> Option<Self> {
        let (addr, prefix) = text.trim().split_once('/')?;
        Self::new(addr.parse().ok()?, prefix.parse().ok()?)
    }

    pub fn addr(&self) -> Ipv4Addr {
        self.addr
    }

    pub fn prefix(&self) -> u8 {
        self.prefix
    }

    pub fn contains(&self, ip: Ipv4Addr) -> bool {
        u32::from(ip) & mask(self.prefix) == u32::from(self.addr)
    }

    /// The two networks share at least one address.
    pub fn overlaps(&self, other: &Ipv4Net) -> bool {
        let shorter = self.prefix.min(other.prefix);
        u32::from(self.addr) & mask(shorter) == u32::from(other.addr) & mask(shorter)
    }

    /// The `n`th address of the network (`0` is the network address itself).
    pub fn host(&self, n: u32) -> Ipv4Addr {
        Ipv4Addr::from(u32::from(self.addr).wrapping_add(n))
    }
}

impl fmt::Display for Ipv4Net {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.addr, self.prefix)
    }
}

fn mask(prefix: u8) -> u32 {
    match prefix {
        0 => 0,
        p => u32::MAX << (32 - u32::from(p.min(32))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(text: &str) -> Ipv4Net {
        Ipv4Net::parse(text).unwrap()
    }

    #[test]
    fn keeps_the_network_address() {
        assert_eq!(net("10.14.0.7/24").to_string(), "10.14.0.0/24");
        assert_eq!(net("0.0.0.0/0").to_string(), "0.0.0.0/0");
        assert!(Ipv4Net::parse("10.0.0.0/33").is_none());
        assert!(Ipv4Net::parse("10.0.0.0").is_none());
    }

    #[test]
    fn tells_overlaps_and_members() {
        assert!(net("10.0.0.0/8").overlaps(&net("10.14.0.0/24")));
        assert!(net("10.14.0.0/24").overlaps(&net("10.0.0.0/8")));
        assert!(!net("10.14.0.0/24").overlaps(&net("10.15.0.0/24")));
        assert!(net("192.168.8.0/24").contains(Ipv4Addr::new(192, 168, 8, 181)));
        assert_eq!(net("10.14.0.0/24").host(1), Ipv4Addr::new(10, 14, 0, 1));
    }
}
