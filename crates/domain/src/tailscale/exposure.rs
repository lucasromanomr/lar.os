//! Publishing one app (a gateway route) on the tailnet or, through Funnel, on the internet.

use crate::DomainError;
use crate::gateway::RouteId;

/// Who can reach a published app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExposureMode {
    /// Only devices on the owner's tailnet.
    Tailnet,
    /// Anyone on the internet (Tailscale Funnel).
    Funnel,
}

/// The HTTPS port on the `ts.net` name. Port 443 stays LarOS's own address, and
/// Funnel only accepts 8443 and 10000 besides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExposurePort(u16);

impl ExposurePort {
    /// Ports Funnel accepts, minus 443 which LarOS keeps for itself.
    pub const FUNNEL: [u16; 2] = [8443, 10000];

    /// Checks `port` for `mode`.
    pub fn new(port: u16, mode: ExposureMode) -> Result<Self, DomainError> {
        if port == 443 {
            return Err(DomainError::Invalid(
                "port 443 is LarOS's own address on the tailnet".into(),
            ));
        }
        if port < 1024 && mode == ExposureMode::Tailnet {
            return Err(DomainError::Invalid("pick a port from 1024 up".into()));
        }
        if mode == ExposureMode::Funnel && !Self::FUNNEL.contains(&port) {
            return Err(DomainError::Invalid(
                "Funnel only accepts ports 8443 and 10000".into(),
            ));
        }
        Ok(Self(port))
    }

    /// The port number.
    pub fn get(self) -> u16 {
        self.0
    }
}

/// A stored exposure: route `route_id` answers on `port` of the `ts.net` name,
/// through LarOS's loopback listener on `internal_port`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exposure {
    pub id: i64,
    pub route_id: RouteId,
    pub mode: ExposureMode,
    pub port: ExposurePort,
    pub internal_port: u16,
}

/// One entry of Tailscale's serve configuration, as LarOS reads and writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServedPort {
    /// HTTPS port on the `ts.net` name.
    pub port: u16,
    /// Loopback port the traffic goes to.
    pub target_port: u16,
    pub funnel: bool,
}

impl Exposure {
    /// What Tailscale must serve for this exposure.
    pub fn served(&self) -> ServedPort {
        ServedPort {
            port: self.port.get(),
            target_port: self.internal_port,
            funnel: self.mode == ExposureMode::Funnel,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_rules() {
        use ExposureMode::{Funnel, Tailnet};
        assert!(ExposurePort::new(8443, Tailnet).is_ok());
        assert!(ExposurePort::new(9000, Tailnet).is_ok());
        assert!(ExposurePort::new(443, Tailnet).is_err());
        assert!(ExposurePort::new(80, Tailnet).is_err());
        assert!(ExposurePort::new(10000, Funnel).is_ok());
        assert!(ExposurePort::new(443, Funnel).is_err());
        assert!(ExposurePort::new(9000, Funnel).is_err());
    }
}
