//! HTTP side of the Cloudflare Tunnel feature, under `/api/v1/cloudflare`.

mod connect;
mod publications;
mod tunnel;

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::cloudflare::{
    ConnectTunnel, GetTunnel, ListPublications, Publish, RemoveTunnel, SetTunnel, Unpublish,
};

pub use connect::{CLOUDFLARE_API_TOKEN_URL, ConnectTunnelBody, ConnectTunnelDto};
pub use publications::{PublicationDto, PublishBody};
pub use tunnel::{ConnectorStateDto, SetTunnelRequest, TunnelDto};

/// Use cases of the Cloudflare Tunnel feature.
#[derive(Debug, Clone)]
pub struct CloudflareState {
    pub get_tunnel: GetTunnel,
    /// Connects using the shared API credential.
    pub connect_tunnel: ConnectTunnel,
    pub set_tunnel: SetTunnel,
    pub remove_tunnel: RemoveTunnel,
    pub list_publications: ListPublications,
    pub publish: Publish,
    pub unpublish: Unpublish,
}

/// Routes under `/api/v1/cloudflare`.
pub fn routes(state: CloudflareState) -> Router {
    Router::new()
        .route("/connect", post(connect::handle))
        .route(
            "/tunnel",
            get(tunnel::get).put(tunnel::put).delete(tunnel::delete),
        )
        .route(
            "/publications",
            get(publications::list).post(publications::create),
        )
        .route("/publications/{id}", delete(publications::delete))
        .with_state(state)
}
