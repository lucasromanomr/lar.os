//! The gateway's HTTP side: route management under `/api/v1/gateway`, and the
//! front layer that hands requests for app host names to the apps.

mod app_entry;
mod app_entry_params;
mod body_sent;
mod cache_control;
mod create;
mod delete;
mod dispatch;
mod frame;
mod frame_headers;
mod gate;
mod list;
mod proxy;
mod tunnel_dispatch;
mod tunnel_gate;
mod tunnel_gateway;
mod tunnel_origin;
mod tunnel_request;
mod update;

use axum::Router;
use axum::routing::{get, patch};
use lar_application::app_access::GetAppAccess;
use lar_application::auth::{Authenticate, Login, Logout};
use lar_application::gateway::{CreateRoute, DeleteRoute, ListRoutes, ProxyTrust, ResolveRoute, UpdateRoute};
use lar_application::two_factor::FinishSignIn;
use lar_domain::gateway::Route;
use serde::Serialize;
use ts_rs::TS;

pub use create::CreateRouteRequest;
pub use dispatch::{ServedOverHttps, front, single_route};
pub use frame::{CHECK_PATH as FRAME_CHECK_PATH, frame_route};
pub use frame_headers::LarOrigin;
pub use proxy::Upstreams;
pub use tunnel_gateway::TunnelGateway;
pub use tunnel_request::CloudflareRequest;
pub use update::UpdateRouteRequest;

/// Use cases of the gateway feature, plus the sign-in pieces its gate reuses.
#[derive(Debug, Clone)]
pub struct GatewayState {
    pub list: ListRoutes,
    pub create: CreateRoute,
    pub update: UpdateRoute,
    pub delete: DeleteRoute,
    pub resolve: ResolveRoute,
    pub login: Login,
    /// The code step for two-factor users; `None` leaves them unable to pass the gate.
    pub finish_sign_in: Option<FinishSignIn>,
    pub logout: Logout,
    pub authenticate: Authenticate,
    /// Which apps a member may reach behind the gate.
    pub app_access: GetAppAccess,
    pub upstreams: Upstreams,
    /// Which local proxies may tell the real client address.
    pub trust: ProxyTrust,
    /// Tunnel-only routing and sign-in. Other listeners use the ordinary gate.
    pub tunnel: Option<TunnelGateway>,
}

/// Whether request tracing should omit the query on a sign-in exchange.
pub(crate) fn private_entry_path(path: &str) -> bool {
    matches!(path, app_entry::PATH | tunnel_gate::ENTER_PATH)
}

/// Routes under `/api/v1/gateway`.
pub fn routes(state: GatewayState) -> Router {
    Router::new()
        .route("/routes", get(list::handle).post(create::handle))
        .route("/routes/{id}", patch(update::handle).delete(delete::handle))
        .with_state(state)
}

/// A route as the web UI sees it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RouteDto {
    #[ts(type = "number")]
    pub id: i64,
    pub hostname: String,
    pub target: String,
    pub gate: bool,
    pub app_id: Option<String>,
    pub enabled: bool,
}

impl From<Route> for RouteDto {
    fn from(r: Route) -> Self {
        Self {
            id: r.id,
            hostname: r.hostname.to_string(),
            target: r.target.to_string(),
            gate: r.gate,
            app_id: r.app_id,
            enabled: r.enabled,
        }
    }
}
