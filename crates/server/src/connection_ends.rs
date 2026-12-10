//! Both ends of each plain-HTTP connection. Handlers keep reading the client
//! as `ConnectInfo<SocketAddr>`; the server's own address the client reached
//! goes in [`ServerAddr`], which the network settings use to refuse turning
//! Wi-Fi off under the browser that asks for it.

use std::net::SocketAddr;

use axum::Router;
use axum::extract::connect_info::{Connected, IntoMakeServiceWithConnectInfo};
use axum::extract::{ConnectInfo, Request};
use axum::serve::IncomingStream;
use lar_api::network::ServerAddr;
use tokio::net::TcpListener;

/// The client and the server address of one accepted connection.
#[derive(Debug, Clone, Copy)]
pub struct Ends {
    client: SocketAddr,
    /// The accepted socket's own address (never the `0.0.0.0` of the listener).
    server: Option<SocketAddr>,
}

impl Connected<IncomingStream<'_, TcpListener>> for Ends {
    fn connect_info(stream: IncomingStream<'_, TcpListener>) -> Self {
        Self {
            client: *stream.remote_addr(),
            server: stream.io().local_addr().ok(),
        }
    }
}

/// `app` as a service that records both ends of every connection.
pub fn make_service(app: Router) -> IntoMakeServiceWithConnectInfo<Router, Ends> {
    app.layer(axum::middleware::map_request(split))
        .into_make_service_with_connect_info::<Ends>()
}

async fn split(ConnectInfo(ends): ConnectInfo<Ends>, mut req: Request) -> Request {
    req.extensions_mut().insert(ConnectInfo(ends.client));
    if let Some(server) = ends.server {
        req.extensions_mut().insert(ServerAddr(server));
    }
    req
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::Extension;
    use axum::routing::get;

    use super::*;

    #[tokio::test]
    async fn handlers_see_both_ends() {
        let app = Router::new().route(
            "/",
            get(
                |ConnectInfo(client): ConnectInfo<SocketAddr>,
                 Extension(ServerAddr(server)): Extension<ServerAddr>| async move {
                    format!("{} {}", client.ip(), server)
                },
            ),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, make_service(app)).await });
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        stream
            .write_all(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        assert!(reply.ends_with(&format!("127.0.0.1 {addr}")), "{reply}");
    }
}
