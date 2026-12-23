//! State and resolved targets for the tunnel-only gateway paths.

use std::sync::Arc;

use lar_application::cloudflare::ResolveTunnelHost;
use lar_application::gateway::{AppEntryTickets, AuthenticateGateSession, CloseGateSession, OpenGateSession};
use lar_domain::DomainError;
use lar_domain::auth::{Clock, TokenSource};
use lar_domain::cloudflare::{AppAddress, AppAddressScope, TunnelHost};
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

    pub(super) async fn gated_target(
        &self,
        scope: &AppAddressScope,
        host: &Hostname,
    ) -> Result<Option<Route>, DomainError> {
        match self.resolver.resolve(scope, host).await? {
            TunnelHost::AppAddress(app) => address_route(app).map(Some),
            TunnelHost::ExplicitRoute(route) if self.resolver.is_published_gate(scope, &route).await? => {
                Ok(Some(route))
            }
            _ => Ok(None),
        }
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
