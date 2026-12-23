use std::net::IpAddr;

use crate::DomainError;

/// Port: how this machine is named and addressed on the home network.
pub trait NetworkIdentity: Send + Sync {
    /// The kernel host name, e.g. `lar`.
    fn hostname(&self) -> Result<String, DomainError>;
    /// All addresses assigned to this machine, for exact local-origin checks.
    fn addresses(&self) -> Result<Vec<IpAddr>, DomainError>;
    /// Private (and Tailscale CGNAT) addresses of the up interfaces, loopback excluded.
    fn private_addresses(&self) -> Result<Vec<IpAddr>, DomainError>;
}
