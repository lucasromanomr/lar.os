//! State and resolved targets for the tunnel-only gateway paths.

use std::sync::Arc;

use lar_application::cloudflare::{ResolveTunnelHost, TunnelAddressView};
use lar_application::gateway::{AppEntryTickets, AuthenticateGateSession, CloseGateSession, OpenGateSession};
use lar_domain::DomainError;
use lar_domain::auth::{Clock, TokenSource};
use lar_domain::cloudflare::{AppAddress, TunnelHost};
use lar_domain::gateway::{GateSessionStore, Hostname, Route, Upstream};

/// Tunnel-only use cases and the ticket registry shared by app-entry and enter.
#[derive(Clone)]
pub struct TunnelGateway {
    pub(super) resolver: ResolveTunnelHost,
    pub(super) tickets: AppEntryTickets,
    pub(super) authenticate: AuthenticateGateSession,
    pub(super) open: OpenGateSession,
    pub(super) close: CloseGateSession,
    pub(super) tokens: Arc<dyn TokenSource>,
}

impl std::fmt::Debug for TunnelGateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TunnelGateway").finish_non_exhaustive()
    }
}

impl TunnelGateway {
    /// Creates the tunnel-only services with one shared clock and ticket registry.
    pub fn new(
        resolver: ResolveTunnelHost,
        sessions: Arc<dyn GateSessionStore>,
        clock: Arc<dyn Clock>,
        tokens: Arc<dyn TokenSource>,
    ) -> Self {
        Self {
            resolver,
            tickets: AppEntryTickets::new(clock.clone(), tokens.clone()),
            authenticate: AuthenticateGateSession::new(sessions.clone(), clock.clone()),
            open: OpenGateSession::new(sessions.clone(), clock, tokens.clone()),
            close: CloseGateSession::new(sessions),
            tokens,
        }
    }
}

pub(super) fn gated_target(view: &TunnelAddressView, host: &Hostname) -> Result<Option<Route>, DomainError> {
    match view.resolve(host) {
        TunnelHost::AppAddress(app) => address_route(app).map(Some),
        TunnelHost::ExplicitRoute(route) if view.is_published_gate(&route) => Ok(Some(route)),
        _ => Ok(None),
    }
}

pub(super) fn address_route(app: AppAddress) -> Result<Route, DomainError> {
    Ok(Route {
        // This route only passes an app id and upstream to the shared gate and proxy.
        id: 0,
        hostname: app.hostname,
        target: Upstream::parse(&format!("http://127.0.0.1:{}", app.port))?,
        gate: true,
        app_id: Some(app.app_id.to_string()),
        enabled: true,
    })
}
