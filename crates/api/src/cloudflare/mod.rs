//! HTTP side of the Cloudflare Tunnel feature, under `/api/v1/cloudflare`.

mod tunnel;

use axum::Router;
use axum::routing::get;
use lar_application::cloudflare::{GetTunnel, RemoveTunnel, SetTunnel};

pub use tunnel::{ConnectorStateDto, SetTunnelRequest, TunnelDto};

/// Use cases of the Cloudflare Tunnel feature.
#[derive(Debug, Clone)]
pub struct CloudflareState {
    pub get_tunnel: GetTunnel,
    pub set_tunnel: SetTunnel,
    pub remove_tunnel: RemoveTunnel,
}

/// Routes under `/api/v1/cloudflare`.
pub fn routes(state: CloudflareState) -> Router {
    Router::new()
        .route(
            "/tunnel",
            get(tunnel::get).put(tunnel::put).delete(tunnel::delete),
        )
        .with_state(state)
}
