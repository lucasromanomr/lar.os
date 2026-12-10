use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::{MacAddress, WakeSender, magic_packet};
use tokio::net::UdpSocket;

/// The usual Wake-on-LAN port ("discard").
const WOL_PORT: u16 = 9;

/// Sends magic packets as UDP broadcasts from a fresh socket each time.
#[derive(Debug, Clone)]
pub struct UdpWakeSender {
    target: SocketAddr,
}

impl UdpWakeSender {
    /// Sends to `target` instead of the limited broadcast address, for tests.
    pub fn new(target: SocketAddr) -> Self {
        Self { target }
    }

    /// `255.255.255.255:9`: every machine on the default route's local network.
    pub fn broadcast() -> Self {
        Self::new(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, WOL_PORT)))
    }
}

#[async_trait]
impl WakeSender for UdpWakeSender {
    async fn send(&self, mac: &MacAddress) -> Result<(), DomainError> {
        let net = |e: std::io::Error| DomainError::external("wake-on-lan", e);
        let socket = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))
            .await
            .map_err(net)?;
        socket.set_broadcast(true).map_err(net)?;
        let packet = magic_packet(mac);
        let sent = socket.send_to(&packet, self.target).await.map_err(net)?;
        if sent != packet.len() {
            return Err(DomainError::external("wake-on-lan", "short send"));
        }
        tracing::info!(%mac, "sent a wake-on-lan packet");
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::time::Duration;

    use lar_domain::power::MAGIC_PACKET_LEN;

    use super::*;

    #[tokio::test]
    async fn sends_the_magic_packet() {
        let listener = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let sender = UdpWakeSender::new(listener.local_addr().unwrap());
        let mac = MacAddress::parse("02:11:22:33:44:55").unwrap();
        sender.send(&mac).await.unwrap();
        let mut buf = [0u8; 256];
        let (n, _) = tokio::time::timeout(Duration::from_secs(2), listener.recv_from(&mut buf))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(n, MAGIC_PACKET_LEN);
        assert_eq!(buf[..n], magic_packet(&mac));
    }
}
