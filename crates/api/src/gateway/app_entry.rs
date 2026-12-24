//! The cookie-only LarOS endpoint that switches a signed-in browser to an app.

use super::tunnel_dispatch::not_found;
use super::tunnel_gateway::gated_target;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{Method, Response, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lar_application::cloudflare::TunnelAddressView;
use lar_application::gateway::AppEntryTicket;
use lar_domain::DomainError;
use lar_domain::auth::SessionDigest;
use lar_domain::gateway::Hostname;

use crate::auth::{Reach, read_token};

use super::app_entry_params::{bytes, query};
use super::gate::{encode, may_use};
use super::tunnel_gate::{entry_next, redirect, response};
use super::{CloudflareRequest, GatewayState, TunnelGateway};

pub(crate) const PATH: &str = "/api/v1/auth/app-entry";
/// Page of the web UI that signs the browser in and returns to [`PATH`] with the same query.
const SIGN_IN_PATH: &str = "/open-app";

pub(super) async fn handle(
    gateway: &GatewayState,
    tunnel: &TunnelGateway,
    view: &TunnelAddressView,
    source: &CloudflareRequest,
    req: Request,
) -> Response<Body> {
    let Some(settings) = &view.snapshot.settings else {
        return not_found();
    };
    if req.method() != Method::GET || !source.https || &source.host != settings.scope.laros_name() {
        return not_found();
    }
    let Some([host, next, binding]) = query(req.uri(), ["host", "next", "state"]) else {
        return response(StatusCode::BAD_REQUEST, "Invalid app entry request.");
    };
    let canonical = Hostname::parse(&host).ok().filter(|name| name.as_str() == host);
    let (Some(host), Some(binding)) = (canonical, bytes(&binding)) else {
        return response(StatusCode::BAD_REQUEST, "Invalid app entry request.");
    };
    let parent = read_token(req.headers(), Reach::of(req.extensions()));
    let route = match gated_target(view, &host) {
        Ok(Some(route)) => route,
        Ok(None) => return not_found(),
        Err(_) => return response(StatusCode::INTERNAL_SERVER_ERROR, "Could not look up the app."),
    };
    let next = encode(&entry_next(Some(&next)));
    let sign_in = || {
        // Not back to the app: only LarOS's own page asks for the password. The page comes
        // here again once there is a session.
        let state = URL_SAFE_NO_PAD.encode(binding);
        redirect(&format!("{SIGN_IN_PATH}?host={host}&next={next}&state={state}"))
    };
    // The token middleware is deliberately bypassed by this gateway endpoint.
    let Some(parent) = parent else {
        return sign_in();
    };
    match gateway.authenticate.execute(&parent).await {
        Ok(user) if may_use(gateway, &user, &route).await => {}
        Ok(_) => return response(StatusCode::FORBIDDEN, "Your account cannot use this app."),
        Err(DomainError::Unauthorized) => return sign_in(),
        Err(_) => {
            return response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not read the LarOS session.",
            );
        }
    }
    let claims = AppEntryTicket {
        host: host.clone(),
        revision: view.snapshot.revision,
        state: SessionDigest::from_bytes(binding),
        parent: SessionDigest::of(&parent),
    };
    match tunnel.tickets.issue(claims) {
        Ok(ticket) => {
            let ticket = URL_SAFE_NO_PAD.encode(ticket.as_bytes());
            redirect(&format!("https://{host}/.lar/enter?ticket={ticket}&next={next}"))
        }
        Err(_) => response(StatusCode::SERVICE_UNAVAILABLE, "Could not start app sign-in."),
    }
}
