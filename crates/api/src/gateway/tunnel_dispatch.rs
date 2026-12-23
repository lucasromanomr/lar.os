//! App-address handling for authenticated Cloudflare connector traffic.

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, Method, Response, StatusCode, header};
use axum::middleware::Next;
use lar_application::cloudflare::TunnelAddressView;
use lar_application::gateway::AppEntryTicket;
use lar_domain::cloudflare::TunnelHost;
use lar_domain::gateway::Route;

use super::cache_control::protect_cache;
use super::dispatch::{laros_response, lookup_failed, serve_route};
use super::proxy::{self, ClientInfo};
use super::tunnel_gateway::address_route;
use super::tunnel_origin;
use super::{CloudflareRequest, GatewayState, TunnelGateway, app_entry, frame_headers, gate, tunnel_gate};

pub(super) struct TunnelDispatch<'a> {
    pub gateway: &'a GatewayState,
    pub tunnel: &'a TunnelGateway,
    pub view: &'a TunnelAddressView,
    pub source: &'a CloudflareRequest,
}

impl TunnelDispatch<'_> {
    pub(super) async fn dispatch(
        &self,
        mut client: ClientInfo,
        mut req: Request,
        next: Next,
        presented: Option<AppEntryTicket>,
    ) -> Response<Body> {
        client.https = self.source.https;
        req.headers_mut().insert(
            "x-forwarded-proto",
            HeaderValue::from_static(if client.https { "https" } else { "http" }),
        );
        let resolved = self.view.resolve(&self.source.host);
        if req.uri().path() == app_entry::PATH {
            if resolved != TunnelHost::LarOS {
                return not_found();
            }
            return app_entry::handle(self.gateway, self.tunnel, self.view, self.source, req).await;
        }
        let entering = req.uri().path() == tunnel_gate::ENTER_PATH;
        match resolved {
            TunnelHost::AppAddress(app) => {
                let port = app.port;
                match address_route(app) {
                    Ok(route) => self.serve(&route, client, req, Some(port), presented).await,
                    Err(e) => lookup_failed(&e),
                }
            }
            TunnelHost::ExplicitRoute(route) => {
                if self.view.is_published_gate(&route) && client.https {
                    self.serve(&route, client, req, None, presented).await
                } else if entering {
                    not_found()
                } else {
                    serve_route(self.gateway, &route, client, req).await
                }
            }
            TunnelHost::LarOS | TunnelHost::OutsideZone if !entering => laros_response(req, next).await,
            _ => not_found(),
        }
    }

    async fn serve(
        &self,
        route: &Route,
        client: ClientInfo,
        mut req: Request,
        automatic_port: Option<u16>,
        presented: Option<AppEntryTicket>,
    ) -> Response<Body> {
        let Some(settings) = &self.view.snapshot.settings else {
            return not_found();
        };
        let scope = &settings.scope;
        let app_id = route.app_id.as_deref().filter(|id| {
            automatic_port.is_some() || self.view.snapshot.apps.iter().any(|app| app.id.as_str() == *id)
        });
        let binding = lar_domain::gateway::GateSessionBinding {
            app_id,
            revision: self.view.snapshot.revision,
        };
        let path = req.uri().path();
        let entering = path == tunnel_gate::ENTER_PATH;
        if !client.https {
            if !entering
                && matches!(*req.method(), Method::GET | Method::HEAD)
                && !proxy::is_websocket(req.headers())
            {
                let path = gate::safe_next(req.uri().path_and_query().map(|p| p.as_str()));
                return tunnel_gate::redirect(&format!("https://{}{path}", route.hostname));
            }
            return tunnel_gate::response(StatusCode::FORBIDDEN, "Use HTTPS to open this app.");
        }
        if entering {
            return tunnel_gate::enter(self.gateway, self.tunnel, route, req, presented, binding).await;
        }
        if path.starts_with(gate::PREFIX) {
            if path == "/.lar/logout"
                && matches!(*req.method(), Method::GET | Method::POST)
                && let Some(token) = gate::read_token(req.headers())
                && self.tunnel.close.execute(&token, &route.hostname).await.is_err()
            {
                return tunnel_gate::response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not sign out of the app.",
                );
            }
            let mut res = gate::handle(self.gateway, client, req).await;
            tunnel_gate::private(&mut res);
            return res;
        }
        let user = if let Some(token) = gate::read_token(req.headers()) {
            match self
                .tunnel
                .authenticate
                .execute(&token, &route.hostname, app_id)
                .await
            {
                Ok(Some(user)) => Some(user),
                Ok(None) => gate::signed_in(self.gateway, req.headers()).await,
                Err(e) => return lookup_failed(&e),
            }
        } else {
            None
        };
        let Some(user) = user else {
            return tunnel_gate::challenge(self.tunnel, route, scope.laros_name().as_str(), &req);
        };
        if !gate::may_use(self.gateway, &user, route).await {
            return tunnel_gate::response(StatusCode::FORBIDDEN, "Your account cannot use this app.");
        }
        if automatic_port.is_some()
            && tunnel_origin::blocks(&req, self.view, scope.laros_name(), &route.hostname)
        {
            return tunnel_gate::response(StatusCode::FORBIDDEN, "This origin cannot modify the app.");
        }
        if let Ok(host) = HeaderValue::from_str(route.hostname.as_str()) {
            req.headers_mut().insert(header::HOST, host);
        }
        let mut res = proxy::forward(&self.gateway.upstreams, &route.target, client, req).await;
        protect_cache(&mut res);
        if let Some(port) = automatic_port {
            frame_headers::rewrite_tunnel(
                res.headers_mut(),
                route.hostname.as_str(),
                port,
                scope.laros_name().as_str(),
            );
        } else {
            frame_headers::drop_lar_cookies(res.headers_mut());
        }
        res
    }
}

pub(super) fn not_found() -> Response<Body> {
    tunnel_gate::response(StatusCode::NOT_FOUND, "Not found.")
}
