//! Frame listeners: one port per app page and scheme, serving
//! [`lar_api::gateway::frame_route`] so a LarOS window can show the app.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use lar_api::gateway::{LarOrigin, Upstreams};
use lar_domain::DomainError;
use lar_domain::apps::{FrameListeners, FrameScheme};
use tokio_rustls::rustls::ServerConfig;
use tokio_util::sync::CancellationToken;

use crate::{connection_ends, https};

/// Implements [`FrameListeners`] with listeners on the same address as LarOS's own.
// shortcut: listeners stay open until LarOS stops (one per app ever opened); close them
// with the app if a home ever has hundreds.
pub struct LanFrameListeners {
    upstreams: Upstreams,
    ip: IpAddr,
    tls: Option<Arc<ServerConfig>>,
    lar: LarOrigin,
    shutdown: CancellationToken,
    // (app port, scheme) -> listener port. Never held across an await.
    open: Mutex<HashMap<(u16, FrameScheme), u16>>,
}

impl std::fmt::Debug for LanFrameListeners {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LanFrameListeners")
            .field("ip", &self.ip)
            .finish_non_exhaustive()
    }
}

impl LanFrameListeners {
    /// `tls` is LarOS's HTTPS configuration, `None` when it serves HTTP only; `lar` is
    /// where LarOS's page lives, the only origin allowed to frame the apps.
    pub fn new(
        ip: IpAddr,
        tls: Option<Arc<ServerConfig>>,
        lar: LarOrigin,
        shutdown: CancellationToken,
    ) -> Self {
        Self {
            upstreams: Upstreams::default(),
            ip,
            tls,
            lar,
            shutdown,
            open: Mutex::default(),
        }
    }

    fn known(&self, key: (u16, FrameScheme)) -> Option<u16> {
        self.open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .copied()
    }
}

#[async_trait]
impl FrameListeners for LanFrameListeners {
    async fn open(&self, app_port: u16, scheme: FrameScheme) -> Result<u16, DomainError> {
        if let Some(port) = self.known((app_port, scheme)) {
            return Ok(port);
        }
        let tls = match scheme {
            FrameScheme::Http => None,
            FrameScheme::Https => Some(
                self.tls
                    .clone()
                    .ok_or(DomainError::Unavailable("LarOS has no HTTPS listener"))?,
            ),
        };
        let listener = tokio::net::TcpListener::bind(SocketAddr::new(self.ip, 0))
            .await
            .map_err(|e| DomainError::external("frame listener", e))?;
        let port = listener
            .local_addr()
            .map_err(|e| DomainError::external("frame listener", e))?
            .port();
        // Two windows asking at once: the first listener recorded wins, the other is dropped.
        {
            let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(&existing) = open.get(&(app_port, scheme)) {
                return Ok(existing);
            }
            open.insert((app_port, scheme), port);
        }
        let app = lar_api::gateway::frame_route(self.upstreams.clone(), app_port, self.lar);
        let stop = self.shutdown.child_token();
        tokio::spawn(async move {
            let served = match tls {
                Some(tls) => https::serve(listener, tls, app, stop).await,
                None => axum::serve(listener, connection_ends::make_service(app))
                    .with_graceful_shutdown(stop.cancelled_owned())
                    .await
                    .map_err(Into::into),
            };
            if let Err(e) = served {
                tracing::warn!(port, error = %e, "frame listener stopped");
            }
        });
        tracing::info!(port, app_port, ?scheme, "frame listener open");
        Ok(port)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::net::Ipv4Addr;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    fn listeners() -> LanFrameListeners {
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        LanFrameListeners::new(ip, None, LarOrigin::default(), CancellationToken::new())
    }

    #[tokio::test]
    async fn one_listener_per_app_port() {
        let frames = listeners();
        let first = frames.open(8096, FrameScheme::Http).await.unwrap();
        assert_eq!(frames.open(8096, FrameScheme::Http).await.unwrap(), first);
        assert_ne!(frames.open(8097, FrameScheme::Http).await.unwrap(), first);
    }

    #[tokio::test]
    async fn https_needs_laros_https() {
        let err = listeners().open(8096, FrameScheme::Https).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable(_)));
    }

    #[tokio::test]
    async fn the_listener_answers_the_check() {
        let app = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let app_port = app.local_addr().unwrap().port();
        let port = listeners().open(app_port, FrameScheme::Http).await.unwrap();
        let mut conn = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: lar.local\r\nConnection: close\r\n\r\n",
            lar_api::gateway::FRAME_CHECK_PATH
        );
        conn.write_all(req.as_bytes()).await.unwrap();
        let mut answer = String::new();
        conn.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 204"), "{answer}");
    }
}
