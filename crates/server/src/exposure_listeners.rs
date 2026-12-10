//! Loopback listeners for apps published through Tailscale: one `127.0.0.1`
//! port per exposure, each serving a single gateway route (gate included).

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use lar_api::gateway::GatewayState;
use lar_domain::DomainError;
use lar_domain::gateway::RouteId;
use lar_domain::tailscale::ExposureListeners;
use tokio_util::sync::CancellationToken;

/// Implements [`ExposureListeners`] with axum servers bound to loopback.
#[derive(Debug)]
pub struct LoopbackListeners {
    gateway: GatewayState,
    shutdown: CancellationToken,
    // Port -> its stop token. Touched only when exposures change, never held across an await.
    open: Mutex<HashMap<u16, CancellationToken>>,
}

impl LoopbackListeners {
    pub fn new(gateway: GatewayState, shutdown: CancellationToken) -> Self {
        Self {
            gateway,
            shutdown,
            open: Mutex::default(),
        }
    }
}

async fn bind(port: u16) -> std::io::Result<tokio::net::TcpListener> {
    tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await
}

#[async_trait]
impl ExposureListeners for LoopbackListeners {
    async fn open(&self, route_id: RouteId, preferred: Option<u16>) -> Result<u16, DomainError> {
        let listener = match preferred {
            Some(port) => match bind(port).await {
                Ok(l) => l,
                Err(_) => bind(0)
                    .await
                    .map_err(|e| DomainError::external("loopback listener", e))?,
            },
            None => bind(0)
                .await
                .map_err(|e| DomainError::external("loopback listener", e))?,
        };
        let port = listener
            .local_addr()
            .map_err(|e| DomainError::external("loopback listener", e))?
            .port();
        let stop = self.shutdown.child_token();
        self.open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(port, stop.clone());
        let app = lar_api::gateway::single_route(self.gateway.clone(), route_id);
        tokio::spawn(async move {
            let served = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
                .with_graceful_shutdown(stop.cancelled_owned())
                .await;
            if let Err(e) = served {
                tracing::warn!(port, error = %e, "exposure listener stopped");
            }
        });
        Ok(port)
    }

    fn close(&self, port: u16) {
        if let Some(stop) = self
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&port)
        {
            stop.cancel();
        }
    }
}
