//! Cloudflare Tunnel use cases: the connector, its token, and the host
//! names published through it.

mod connect_discovery;
mod connect_tunnel;
mod credential_service;
mod credential_worker;
mod finish_oauth;
mod get_tunnel;
mod list_publications;
mod oauth_pending;
mod publish;
mod remove_tunnel;
mod restore_tunnel;
mod set_tunnel;
mod start_oauth;
mod tunnel_lock;
mod unpublish;

#[cfg(test)]
mod connect_fake;
#[cfg(test)]
mod connect_tests;
#[cfg(test)]
mod discovery_tests;
#[cfg(test)]
mod fake;
#[cfg(test)]
mod remove_tests;

pub use connect_tunnel::{ConnectOutcome, ConnectRequest, ConnectTunnel, TunnelCandidate, TunnelChoice};
pub use credential_service::CredentialService;
pub use credential_worker::CredentialWorker;
pub use finish_oauth::{FinishCloudflareOAuth, OAuthCallback};
pub use get_tunnel::{GetTunnel, TunnelOverview};
pub use list_publications::ListPublications;
pub use oauth_pending::OAuthPending;
pub use publish::{Publish, PublishRequest};
pub use remove_tunnel::RemoveTunnel;
pub use restore_tunnel::RestoreTunnel;
pub use set_tunnel::SetTunnel;
pub use start_oauth::StartCloudflareOAuth;
pub use tunnel_lock::TunnelLock;
pub use unpublish::Unpublish;
