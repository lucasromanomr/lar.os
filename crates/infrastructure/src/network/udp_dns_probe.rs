use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::network::DnsProbe;
use tokio::net::UdpSocket;

/// How long one server has to answer.
const ANSWER_LIMIT: Duration = Duration::from_secs(3);

/// Asks a server for the root zone's name servers over UDP, the smallest
/// question every resolver can answer, and checks for a "no error" reply.
#[derive(Debug, Clone)]
pub struct UdpDnsProbe {
    port: u16,
}

impl Default for UdpDnsProbe {
    fn default() -> Self {
        Self { port: 53 }
    }
}

impl UdpDnsProbe {
    /// Asks on `port` instead of 53 (tests).
    pub fn on_port(port: u16) -> Self {
        Self { port }
    }

    async fn ask(&self, server: IpAddr) -> std::io::Result<bool> {
        let local: IpAddr = match server {
            IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
            IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
        };
        let socket = UdpSocket::bind(SocketAddr::new(local, 0)).await?;
        socket.connect(SocketAddr::new(server, self.port)).await?;
        let mut id = [0u8; 2];
        getrandom::fill(&mut id).map_err(std::io::Error::other)?;
        let id = u16::from_be_bytes(id);
        socket.send(&root_ns_query(id)).await?;
        let mut reply = [0u8; 512];
        // Replies to someone else's question (wrong id) are skipped until the time runs out.
        loop {
            let n = socket.recv(&mut reply).await?;
            if let Some(ok) = answer(id, &reply[..n]) {
                return Ok(ok);
            }
        }
    }
}

#[async_trait]
impl DnsProbe for UdpDnsProbe {
    async fn answers(&self, server: IpAddr) -> bool {
        match tokio::time::timeout(ANSWER_LIMIT, self.ask(server)).await {
            Ok(Ok(ok)) => ok,
            Ok(Err(e)) => {
                tracing::debug!(%server, error = %e, "dns probe failed");
                false
            }
            Err(_) => false,
        }
    }
}

/// A standard query, recursion desired, for `. NS IN`.
fn root_ns_query(id: u16) -> [u8; 17] {
    let [a, b] = id.to_be_bytes();
    [a, b, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1]
}

/// `Some(true)` for a "no error" reply to `id`, `Some(false)` for any other
/// reply to it, `None` when the packet is not a reply to `id`.
fn answer(id: u16, packet: &[u8]) -> Option<bool> {
    if packet.len() < 12 || packet[..2] != id.to_be_bytes() || packet[2] & 0x80 == 0 {
        return None;
    }
    Some(packet[3] & 0x0f == 0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_replies_to_its_own_question() {
        let mut reply = root_ns_query(7).to_vec();
        assert_eq!(answer(7, &reply), None, "a question is not a reply");
        reply[2] |= 0x80;
        assert_eq!(answer(7, &reply), Some(true));
        assert_eq!(answer(8, &reply), None);
        reply[3] = 0x05; // REFUSED
        assert_eq!(answer(7, &reply), Some(false));
        assert_eq!(answer(7, &reply[..5]), None);
    }

    #[tokio::test]
    async fn asks_a_server_and_fails_once_it_is_gone() {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            let mut buf = [0u8; 512];
            let (n, from) = server.recv_from(&mut buf).await.unwrap();
            buf[2] |= 0x80;
            server.send_to(&buf[..n], from).await.unwrap();
        });
        let probe = UdpDnsProbe::on_port(port);
        assert!(probe.answers(IpAddr::V4(Ipv4Addr::LOCALHOST)).await);
        // The fake is gone: the port is closed and the question fails at once.
        assert!(!probe.answers(IpAddr::V4(Ipv4Addr::LOCALHOST)).await);
    }
}
