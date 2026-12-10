//! HTTP side of the Cloudflare Tunnel feature, under `/api/v1/cloudflare`.

mod publications;
mod tunnel;

use axum::Router;
use axum::routing::{delete, get};
use lar_application::cloudflare::{GetTunnel, ListPublications, Publish, RemoveTunnel, SetTunnel, Unpublish};

pub use publications::{PublicationDto, PublishBody};
pub use tunnel::{ConnectorStateDto, SetTunnelRequest, TunnelDto};

/// Use cases of the Cloudflare Tunnel feature.
#[derive(Debug, Clone)]
pub struct CloudflareState {
    pub get_tunnel: GetTunnel,
    pub set_tunnel: SetTunnel,
    pub remove_tunnel: RemoveTunnel,
    pub list_publications: ListPublications,
    pub publish: Publish,
    pub unpublish: Unpublish,
}

/// Routes under `/api/v1/cloudflare`.
pub fn routes(state: CloudflareState) -> Router {
    Router::new()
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
