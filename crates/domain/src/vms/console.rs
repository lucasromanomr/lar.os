//! Ports for a machine's screen: its VNC server, reached only from the host.

use async_trait::async_trait;

use crate::DomainError;

/// An open connection to a machine's VNC server. Methods take `&self` so the
/// screen can be read while keys and clicks are written.
#[async_trait]
pub trait ConsoleLink: Send + Sync {
    /// Next bytes from the machine; `None` once the connection has closed.
    async fn read(&self) -> Option<Vec<u8>>;
    /// Sends bytes to the machine, waiting until they are written.
    async fn write(&self, bytes: &[u8]) -> Result<(), DomainError>;
}

/// Port: opens the VNC server libvirt runs on a loopback port.
#[async_trait]
pub trait ConsoleDialer: Send + Sync {
    async fn dial(&self, port: u16) -> Result<Box<dyn ConsoleLink>, DomainError>;
}
