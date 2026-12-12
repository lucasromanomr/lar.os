//! [`ConsoleDialer`] over TCP to the VNC server QEMU opens on the loopback.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::vms::{ConsoleDialer, ConsoleLink};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::Mutex;

/// Bytes read from the screen at a time.
const CHUNK: usize = 64 * 1024;

/// Connects to `127.0.0.1:<port>`; libvirt never exposes VNC elsewhere here.
#[derive(Debug, Default, Clone, Copy)]
pub struct TcpConsoleDialer;

#[async_trait]
impl ConsoleDialer for TcpConsoleDialer {
    async fn dial(&self, port: u16) -> Result<Box<dyn ConsoleLink>, DomainError> {
        let stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .map_err(|e| DomainError::external("vnc", e))?;
        let (reader, writer) = stream.into_split();
        Ok(Box::new(TcpLink {
            reader: Mutex::new(reader),
            writer: Mutex::new(writer),
        }))
    }
}

/// The two halves sit behind their own locks so a read and a write never wait
/// on each other; each lock has one user at a time (the bridge's two sides).
struct TcpLink {
    reader: Mutex<OwnedReadHalf>,
    writer: Mutex<OwnedWriteHalf>,
}

#[async_trait]
impl ConsoleLink for TcpLink {
    async fn read(&self) -> Option<Vec<u8>> {
        let mut buf = vec![0; CHUNK];
        match self.reader.lock().await.read(&mut buf).await {
            Ok(0) | Err(_) => None,
            Ok(n) => {
                buf.truncate(n);
                Some(buf)
            }
        }
    }

    async fn write(&self, bytes: &[u8]) -> Result<(), DomainError> {
        self.writer
            .lock()
            .await
            .write_all(bytes)
            .await
            .map_err(|e| DomainError::external("vnc", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn relays_both_ways_and_sees_the_close() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            s.write_all(b"RFB 003.008\n").await.unwrap();
            let mut got = [0; 4];
            s.read_exact(&mut got).await.unwrap();
            got
        });
        let link = TcpConsoleDialer.dial(port).await.unwrap();
        assert_eq!(link.read().await.unwrap(), b"RFB 003.008\n");
        link.write(b"keys").await.unwrap();
        assert_eq!(&server.await.unwrap(), b"keys");
        assert_eq!(link.read().await, None);
    }

    #[tokio::test]
    async fn a_closed_port_is_an_error() {
        // Keep the port reserved without listening so parallel tests cannot take it.
        let socket = tokio::net::TcpSocket::new_v4().unwrap();
        socket.bind(([127, 0, 0, 1], 0).into()).unwrap();
        let port = socket.local_addr().unwrap().port();
        assert!(TcpConsoleDialer.dial(port).await.is_err());
    }
}
